# Changelog

All notable changes are listed here. The format follows Conventional Commits.
Release notes on GitHub are generated from the commits by `scripts/release_notes.py`.

## Unreleased

## 0.3.0 - 2026-12-11

### Features

- **game:** Health comes back while you stand or crouch still: 1 point every 2 seconds. Moving,
  taking a hit or pausing restarts the count.
- **game:** The game says which build runs: the first line at startup, `--version` (or `-V`), the
  corner of the main menu and the Credits page, for example `Rust & Robbery 0.3.0 (abc1234, release)`.
- **game:** The menu sounds like a tavern: a knock on the table, a rustle of parchment, a coin clink.

### Fixes

- **game:** Things in an open chest lie on a quilt, large and centred, so you can see them; they no
  longer reach into the closed lid, and aiming at them picks the thing, not the chest.
- **e2e:** The rendered smoke run shows the yard from its middle again.

## 0.2.0 - 2026-12-11

### Features

- **game:** A tavern main menu with New game, Continue, Controls and Credits, and a job board that
  shows each job, its best run and why a locked job is still locked.
- **game:** A parchment pause card over the stopped game: resume, journal, save, load, restart, quit.
- **game:** The Merchant's Mansion and the Guild Warehouse are playable from the menu, from briefing
  to debrief, each with its own guards, loot and route. Missions unlock in a fixed order.
- **game:** Treasure chests: tap F to yank the lid open (loud), hold F to ease it open (silent),
  locked chests need their key. Take the top item, then the rest.
- **game:** Pickups glint softly when you look at them; valuables twinkle in the light.
- **game:** A lower moon, a stronger band of stars and ground mist that torches light up.
- **game:** New models for the bow, the sword and the blackjack in hand, detailed guards with
  clothing and gear, and furnished levels with candles, bread, goblets, purses and furniture.
- **game:** Footsteps that sound like the floor (stone, wood, gravel, carpet), creaking boards,
  clacking stones and loud falls that guards can hear.
- **game:** End-to-end journeys through the built game, scripted input (`--script`), frame
  recording (`--record`) and GIF clips of the tutorial in the docs.

### Fixes

- **game:** The fixed-step world stops in the menus; weapons in hand no longer warp.
- **game:** Locked mission doors are locked again after a restart or a quickload.
- **game:** Sound state is reset when a save is loaded; a profile that cannot be saved is reported.
- **game:** An `--autoplay` run that never reaches a level fails after two minutes instead of
  running forever; a script `exit` is refused together with `--autoplay`.
- **game:** A `--record` folder that cannot be created stops the run with a clear message.
- **game:** Input scripts may start with a UTF-8 byte order mark.

## 0.1.0 - 2026-12-10

### Features

- **core:** Engine-free rules for stealth, guard AI, inventory, health, bow, missions, saves, campaign,
  profile, animals and the main menu.
- **game:** Playable tutorial "Old Benedikt's Practice Yard": guards with sight and hearing, light gem,
  blackjack, sword, bow with broadhead, water and blunt arrows, loot, map, F5/F9 saves, pause menu,
  synthesized sound, night sky with stars and ground mist.
- **game:** Mansion and warehouse levels can be walked with `--mission` (preview; missions follow in 0.2.0).
- **game:** `--autoplay` and `--headless` run the whole tutorial without a player for end-to-end tests.
