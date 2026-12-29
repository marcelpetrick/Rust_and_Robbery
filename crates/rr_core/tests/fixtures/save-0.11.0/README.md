<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Rust & Robbery 0.11.0 saves

The release build of commit `6acf2c56f240ad0d05332dd542e034145c773d8bf02674e65ae4f3e277c216e8` on
`rc/v0.11.0` wrote these files on 2026-12-29. The code that saves and loads did not change between that commit and the tag
`v0.11.0`. Each file is unchanged from that run. The tests that read them are `rr_core`
`save::tests::published_v0_11_0_quicksaves_keep_the_fight`,
`campaign::profile::tests::published_v0_10_0_and_v0_11_0_profiles_load_unchanged` and `rr_game`
`savegame::tests::published_v0_11_0_saves_load_in_the_game_and_play_goes_on` (WISH-068, WISH-081). They are the contract
of save version 6 (plan v0.11.0, D13).

| File | Level | What it holds | SHA-256 |
|---|---|---|---|
| `quicksave-tutorial.json` | Practice yard | Two shot arrows that stay in the straw targets, the shed door open, no fight | `fe0f81a10c0ea145b318360be93c3fff707a0aa1dd4f97b4adde5e9aa4271f66` |
| `quicksave-mansion.json` | Mansion | Gustav in the middle of his strike, with four wound points and the attack token; the thief's block is raised | `c99bc56f839e540b65c8869240c88d39fbc2a9ff27a8f75befb4997d2d253fa5` |
| `quicksave-mansion-fallen.json` | Mansion | Gustav dead on the ground after the last cut; no fight, no token, the block down | `d50021ecf477dcf29c89b98fbe3fd3da671ffa2e2c52d678df68e106bb9630cc` |
| `profile.json` | Profile | The yard finished, 203 crowns, its best run | `f6088c1c43c54a86dc897d40ac4c4fb7ca48f47e5d9642e8fff3686788b70efa` |

## How they were made

1. Build the commit: `cargo build --release --locked -p rr_game`.
2. The yard and the profile: `rust_and_robbery --headless --autoplay --save-dir <saves>`.
3. The mansion: `rust_and_robbery --headless --save-dir <saves> --mission mansion --equip sword --spawn
   -0.45,0,15.5,180,2 --script <file> --frames 620`, where the file holds the steps of
   `docs/media/scripts/play-duel.txt`. For the strike it stops after `440 hold cancel` and ends with
   `466 press quicksave`; for the fallen guard it holds every step and ends with `580 press quicksave`.

You can see that a copy is unchanged when `sha256sum *.json` prints the sums in the table above. `.gitattributes` keeps
the files with LF line ends on every system, so the sums hold everywhere.
