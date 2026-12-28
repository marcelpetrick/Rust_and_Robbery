<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Release gallery

This page shows the training mission, Old Benedikt's Practice Yard, in each public release.
Newest release first. Scroll down to see how the yard grew.

Each picture is 1600 x 900 pixels. Dates are the GitHub publication dates (UTC).
They can be one day later than the dates in the changelog.

## Where the pictures come from

- Each picture was taken with that release's own published Linux build, after its SHA-256 matched `SHA256SUMS.txt`.
- Every release shows the same spot: the middle of the yard, looking at the lit gate past the brazier
  (`--spawn 0,0,-6,180,5`; v0.1.0 takes no pitch, so `--spawn 0,0,-6,180`).
- Machine: NVIDIA RTX A2000 laptop GPU, offscreen, 1600 x 900.
- The pictures are stored with a 224-colour palette to keep each file small. Small colour steps can show in the mist.

## Add a release to this page

Do these steps on a machine with a graphics card, once the release is published.

1. Download the Linux archive into a new, empty folder:
   `gh release download v0.5.1 --repo marcelpetrick/Rust_and_Robbery --pattern '*linux-gnu.tar.gz' --pattern SHA256SUMS.txt`.
   You are done when the folder holds the `.tar.gz` file and `SHA256SUMS.txt`.
2. Check the archive: `grep linux-gnu.tar.gz SHA256SUMS.txt | sha256sum -c -`. The line must end with `OK`.
3. Unpack it: `tar -xzf rust_and_robbery-v0.5.1-x86_64-unknown-linux-gnu.tar.gz --strip-components=1`.
4. Take the picture with a new, empty save folder:
   `./rust_and_robbery --offscreen --spawn 0,0,-6,180,5 --save-dir saves --screenshot yard.png`.
   You are done when the program exits with 0 and `yard.png` is 1600 x 900 pixels.
   For v0.1.0 use `--spawn 0,0,-6,180`: that release takes no pitch.
5. Save the picture as `docs/gallery/v0.5.1-yard.png` with a palette:
   `magick yard.png -colors 224 PNG8:docs/gallery/v0.5.1-yard.png`. Keep it under 600 KB.
6. Add a section at the top of the list below. Take the date from `gh release list`
   and the one-line summary from [the changelog](../CHANGELOG.md).
7. Check the page: `./localPipeline.sh tools markdown` ends with `PIPELINE PASSED`.

## v0.10.0 - published 2026-12-28

[Release v0.10.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.10.0)

What changed: the fight, part 3. Arrows wound or kill by where they hit, stay where they hit and can be taken back, and a
guard who sees you coming survives the first cut. The yard itself looks as it did in v0.9.1.

![Practice yard in v0.10.0: the brazier burns before the lit gate, and its light lies on the wet cobbles of the yard](gallery/v0.10.0-yard.png)

## v0.9.1 - published 2026-12-26

[Release v0.9.1](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.9.1)

What changed: the fight, part 2. Blows land where the swing meets the guard, gloved hands hold the weapons, and the old
town shows its age: worn walls and a little rust. v0.9.0 was tagged but never published, so it has no picture.

![Practice yard in v0.9.1: the yard wall has crumbled at its top and shows darker, repaired stones, moss and damp lie at its foot, and the brazier burns before the gate](gallery/v0.9.1-yard.png)

## v0.8.1 - published 2026-12-25

[Release v0.8.1](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.8.1)

What changed: the parts list. The release page names every library, font and texture of the game in SPDX and CycloneDX.
The game is the same as v0.8.0.

![Practice yard in v0.8.1: the same yard as in v0.8.0, the brazier before the gate, cobbles with kerb stones and the dark lawn](gallery/v0.8.1-yard.png)

## v0.8.0 - published 2026-12-25

[Release v0.8.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.8.0)

What changed: the fight, part 1. Blows have a wind-up, the arrow lies on the string, guards keep their distance, and
the menu has a Graphics page. The yard looks as in v0.7.0.

![Practice yard in v0.8.0: the brazier throws warm light on scanned cobbles before the gate, kerb stones edge the paving, and the lawn lies dark](gallery/v0.8.0-yard.png)

## v0.7.0 - published 2026-12-24

[Release v0.7.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.7.0)

What changed: the look. Walls, paving and ground wear photo-scanned textures, the night is tuned, kerb stones edge the
paving, and four presets set the graphics quality.

![Practice yard in v0.7.0: the brazier throws warm light on scanned cobbles before the gate, kerb stones edge the paving, and the lawn lies dark](gallery/v0.7.0-yard.png)

## v0.6.1 - published 2026-12-23

[Release v0.6.1](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.6.1)

What changed: one fix. Quitting the game in its first seconds no longer crashes it. The yard looks as in v0.6.0.

![Practice yard in v0.6.1: the brazier with live flames before the lit gate, a tree and dark bushes along the left wall, and Benedikt's first line](gallery/v0.6.1-yard.png)

## v0.6.0 - published 2026-12-23

[Release v0.6.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.6.0)

What changed: a harp plays in the menu and, quietly, in a job. Guards, dogs, wounds, keys, saves and menus got
many fixes. The yard looks as in v0.5.2.

![Practice yard in v0.6.0: the brazier with live flames before the lit gate, a tree and dark bushes along the left wall, and Benedikt's first line](gallery/v0.6.0-yard.png)

## v0.5.2 - published 2026-12-13

[Release v0.5.2](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.5.2)

What changed: fixes only. Guards no longer walk through walls, a quicksave is checked before it is written,
and menus, aiming while leaning and the map behave. The yard looks as in v0.5.1.

![Practice yard in v0.5.2: the brazier with live flames before the lit gate, a tree and dark bushes along the left wall, and Benedikt's first line](gallery/v0.5.2-yard.png)

## v0.5.1 - published 2026-12-13

[Release v0.5.1](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.5.1)

What changed: the game plays sound again, and the Mansion and the Warehouse start with the bow,
the sword, the blackjack and a full quiver. The yard looks as in v0.5.0.

![Practice yard in v0.5.1: the brazier with live flames before the lit gate, a tree and dark bushes along the left wall, and the hint "Lesson 1 of 11"](gallery/v0.5.1-yard.png)

## v0.5.0 - published 2026-12-12

[Release v0.5.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.5.0)

What changed: new models for the props and fixtures, trees, bushes and hedges to hide in,
and guards with shaped bodies, idle life and wooden peg legs.

![Practice yard in v0.5.0: a new brazier with live flames before the lit gate, a tree and dark bushes along the left wall, and the hint "Lesson 1 of 11"](gallery/v0.5.0-yard.png)

## v0.4.0 - published 2026-12-12

[Release v0.4.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.4.0)

What changed: a journal on J, cats and dogs in the levels, free choice of jobs,
and a tutorial with eleven numbered lessons.

![Practice yard in v0.4.0: the lit gate past the brazier under a starry sky, warm mist by the walls and the hint "Lesson 1 of 11"](gallery/v0.4.0-yard.png)

## v0.3.0 - published 2026-12-12

[Release v0.3.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.3.0)

What changed: health comes back while you stand still, the game shows its build version,
and the menu sounds like a tavern.

![Practice yard in v0.3.0: the lit gate past the brazier under a starry sky, with Benedikt's first line](gallery/v0.3.0-yard.png)

## v0.2.0 - published 2026-12-11

[Release v0.2.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.2.0)

What changed: a tavern main menu and job board, the Merchant's Mansion and the Guild Warehouse
as playable missions, treasure chests, a lower moon with a stronger band of stars, and new models.

![Practice yard in v0.2.0: the lit gate past the brazier under a starry sky, with Benedikt's first line](gallery/v0.2.0-yard.png)

## v0.1.0 - published 2026-12-11

[Release v0.1.0](https://github.com/marcelpetrick/Rust_and_Robbery/releases/tag/v0.1.0)

What changed: the first playable release, with the tutorial "Old Benedikt's Practice Yard",
guards with sight and hearing, the light gem, three weapons and synthesized sound.

![Practice yard in v0.1.0: the lit gate past a single candle stand under a starry sky, with Benedikt's first line](gallery/v0.1.0-yard.png)
