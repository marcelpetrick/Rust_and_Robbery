# Decision record 0003: Sound effects and surface noise

Purpose: record how WISH-021 and WISH-022 are met, and why.
Git history gives the timestamp of each change to this file.

## Inputs

- WISH-021 (owner, 2026-12-10): "We shall have sound effects. Use Creative Commons or render yourself, but good ones, not lousy, for footsteps and stuff."
- WISH-016 and WISH-018 (owner, 2026-12-10): a main menu in a lord's hall with a tavern feeling. The menu sends a `MenuSound` message for every move, page turn, choice and step back; until now no sound played.
- WISH-022 (owner, 2026-12-10): "Walking on grass is more silent than on stones or wood. Wood creaks. Stones make clack clack. Falling things also make a noise."

## Decisions

| ID | Decision | Rationale |
|---|---|---|
| DEC-SND-001 | Keep every sound synthesized in code for now. No recorded sample is bundled. | The owner allowed recorded Creative Commons (CC0) packs or self-rendered sounds. On 2026-12-10 the hand-over folder held no audio file and the downloads folder held no Kenney pack (`rpg-audio`, `impact-sounds`). So the synthesized bank was improved instead. Synthesis keeps DEC-IN-006 (no downloaded assets) intact and needs no new provenance rows. |
| DEC-SND-002 | The sound bank holds several takes of every recipe (6 per footstep, 4 per board creak, 3 per landing, drop, leaf rustle and peg tock, 2 otherwise). A shuffler never plays the same take twice in a row and varies pitch (±6 %) and level (0 to -1.5 dB). | Ten steps in a row must not sound like one step ten times. The bank is keyed by recipe, so recorded CC0 takes can replace synthesized ones later without touching gameplay code. |
| DEC-SND-003 | One physical model per floor: a body thud, a muffled sole noise, a contact click, ringing floor modes, grains for loose floors, early room reflections for hard indoor floors, and a DC-blocking high-pass. Stone has a crisp heel-then-toe pair 60 to 120 ms apart. Wood has a hollow, low knock; the creak is its own sound. | Matches WISH-022 ("stones make clack clack", "wood creaks") and is checked by spectral and onset tests instead of by ear. |
| DEC-SND-004 | Rules order footstep loudness: carpet < grass < earth < straw < wood < stone < gravel. Earth and straw got their own rules surface. Cobbles count as stone. | The old mapping made earth sound like grass and straw like carpet. Cobbles are stone, so they share its loudness. |
| DEC-SND-005 | About 30 % of steps on floorboards creak. The roll comes from the step's position (`rr_core::stealth::step_roll`), so the noise the guards hear and the creak the player hears always agree. | No shared random state between the noise system and the audio system. |
| DEC-SND-006 | Anything that falls sends an `Impact` (new module `falls`). Loudness grows with the cube root of the mass, with the speed of the hit, and with the hardness of the floor. A guard going down (for any reason) is detected by watching the guard's state, so every knockout, kill or poisoning sounds the same way. | One message feeds both the guards' hearing and the audio. The cube root keeps a body louder than a purse without being a hundred times louder. |
| DEC-SND-007 | Mix: effects at -16 dBFS, footsteps at -20 dBFS, voices at -21 dBFS, measured as a gated RMS (10 ms blocks, 30 dB relative gate). Every clip peaks below -1 dBFS. | Close in spirit to a loudness target of -16 LUFS for effects. It has no frequency weighting, so it is **not** LUFS; the docs say so. The game has no ambience track yet. |
| DEC-SND-008 | World sounds use a spatial scale of 0.3: full volume within 3.3 m, then -12 dB per doubling of the distance (Bevy's spatial audio falls off with the square of the distance). Guards' footsteps play for the player only; they make no gameplay noise. | At the default scale of 1 a sound 6 m away plays at 1/36 of its volume (-31 dB). A guard walking on stone 10 m away now plays above -50 dBFS. Guard steps as noise would make guards alert each other by walking. |
| DEC-SND-009 | Menu sounds (WISH-016) are synthesized tavern sounds: a knuckle knock on the oak table when the highlight moves, a parchment rustle when a page turns (job board, briefing, a read-only page), a coin clinking onto the table when something is chosen, and a soft, low thud when going back. They play in the player's head on a new UI bus at -19 dBFS, 3 dB under the effects and 2 dB over the voices. The old unused `MenuClick` recipe is replaced by these four. | The knock, rustle and coin come from the tavern table the menu shows, so they fit the look of WISH-018. A separate bus lets menu sounds be set apart from gameplay effects. The game has no volume slider yet. Each sound therefore goes through the same path as every effect: bus level, then Bevy's global volume. A future volume setting can scale the UI bus alone. |

Evidence for DEC-SND-009 (automated, run by `cargo test` in `localPipeline.sh`, except the one recording named below):

- Mapping from input to sound: `rr_game` `menu::tests::every_input_has_its_menu_sound`, `the_tavern_menu_is_drawn_and_driven_by_keys` (the exact sounds of a key sequence).
- Mapping from sound to recipe and bus: `audio::tests::every_menu_sound_has_its_own_tavern_recipe_on_the_ui_bus`, `audio::mix::tests::buses_have_their_levels`.
- Synthesis is not silent, stays in -1..1, is deterministic per seed and differs between seeds, and each sound has its character (the coin is brightest, the thud darkest, the page noisiest): `audio::synth::tests::menu_sounds_are_short_bounded_deterministic_and_distinct`, `effect_lengths_are_exact`, `effect_fingerprints_stay_stable`.
- Playback: `audio::tests::a_menu_sound_plays_in_the_head_at_the_ui_level` (not spatial, within 2 dB under the UI bus level). `audio::tests::synthesized_sounds_reach_the_audio_output` shows that the sounds are registered with Bevy's audio player; this test checks the schedule, not the speakers. The recording proves the output: over a 12 s window (about 10.2 s of samples kept) of `--offscreen --autoplay`, taken from the sink monitor on the owner's machine on 2026-12-12, v0.4.0 and v0.5.0 gave RMS 0 and peak 0 (no sound); the fix at `aceb34a` gave RMS 2859.9 and peak 18790, and at `f7fdf56` RMS 2886.5 and peak 18358. How: run the release build with `--offscreen --autoplay --frames 1500` and a fresh `--save-dir`, and after 7 s record for 12 s with `parec --device=<monitor of the output sink>` (here `alsa_output.pci-0000_00_1f.3.analog-stereo.monitor`) and `--format=s16le --rate=48000 --channels=2 --raw`; RMS and peak are computed from the samples. It stays manual because the CI runners have no sound device.

## Open items

- No emitter exists yet for dropped items, thrown meat or chest lids, because the game has no item dropping, meat throwing or openable chest yet. Arrows already sound and make noise where they stick. The rule (`impact_loudness`), the message (`Impact` with `ImpactKind::Item` and `ImpactKind::Meat`) and the sounds (`Drop`, `MeatSlap`, `ChestLid`) are ready for them.
- A blackjack knockout sends its own body-drop noise from `equipment.rs` and the collapse watcher sends another. Guards hear the louder one, so the result is the same. Removing the first is a one-line follow-up in `equipment.rs`.
- The menu has no volume slider. When one is added, scale the UI bus (`mix::Bus::Ui`) and the effects separately.
- If CC0 packs are handed over later, choose takes per floor, add one provenance row per file (source URL, license, SHA-256) and replace the synthesized takes in the bank.
