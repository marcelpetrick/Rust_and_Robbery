# Graphics presets and the post-processing stack

Purpose: describe the four graphics presets, what each effect does, where it runs, what it costs, and how to check
the result. Owner wish: WISH-033, 2026-12-11, see [owner wishes](../decisions/0002-owner-wishes.md).
Code: `rr_game::graphics` (presets and the systems that apply them), `rr_game::level` (flame flicker and light
jitter), `rr_game::viewmodel::camera` (the second camera).

## 1. Choose a preset

1. In the main menu, open **Graphics** and press Enter on a preset (WISH-084). It applies at once and is saved in
   the player profile. Without a saved choice the game uses `high`.
2. Look at the FPS counter in the upper-left corner. If it stays below 30 in the yard, try the next lower preset.

`--quality low|medium|high|ultra` on the command line wins for that run and is not saved. Why a switch can apply at
once while the game runs (study of 2026-12-24) is MENU-A13 in [the menu design](menu.md#5-decisions-and-assumptions). `--headless` draws nothing, so it refuses `--quality` (exit code 2). A wrong name stops the game with
`--quality: unknown quality "…" (expected low, medium, high or ultra)` and the usage line.

## 2. The presets

| Effect | Low | Medium | High (default) | Ultra |
|---|---|---|---|---|
| Edge smoothing | FXAA | 4x MSAA (as in 0.3.0) | SMAA (high) | TAA, plus SMAA for the weapon, plus light sharpening (CAS 0.3) |
| Ambient occlusion (SSAO) | off | off | medium (8 samples) | high (18 samples) |
| Shadow filter | hardware 2x2 | Gaussian | Gaussian | temporal (smoothed by TAA) |
| Moon shadow map | 1024 px, 2 cascades | 2048 px, 3 cascades | 2048 px, 3 cascades | 4096 px, 4 cascades |
| Lamp shadow maps | none | 2 nearest, 1024 px | 3 nearest, 1024 px | 6 nearest, 1024 px |
| Contact shadows | off | off | off | moon and the shadowed lamps |
| Mist sample jitter | off | off | off | 0.5 (smoothed by TAA) |
| Colour grading | on | on | on | on |
| Vignette | off | on | on | on |
| Flame flicker and light jitter | on | on | on | on |
| Fine detail (the yard's kerb stones) | off | on | on | on |

The table is the function `graphics::settings`. The test `each_preset_has_its_exact_settings` checks every cell.

Version 0.3.0 gave shadow maps to a fixed list of lamps in each level: 3 in the yard (one torch, two braziers),
4 in the mansion (torches 1, 3, 6 and 10) and 3 in the warehouse (torches 1 and 2, brazier 4). Those lists are gone.
Now the picker in `graphics` is the only place that decides: the levels spawn every lamp without a shadow map, and
the nearest burning torches and braziers get one. Compared with 0.3.0:

| Level | 0.3.0 | Low | Medium | High | Ultra |
|---|---|---|---|---|---|
| Yard | 3 | 0 | 2 (one fewer) | 3 (same) | 6 (three more) |
| Mansion | 4 | 0 | 2 (two fewer) | 3 (one fewer) | 6 (two more) |
| Warehouse | 3 | 0 | 2 (one fewer) | 3 (same) | 4 (one more) |

The preset number is a cap: a level with fewer burning torches and braziers has fewer shadowed lamps. The yard and
the mansion have 9 torches and braziers each, the warehouse 4 (candles never cast shadow maps). So `medium` and
`high` never render more lamp shadow maps than 0.3.0. They render the ones nearest the eye, where 0.3.0 rendered a
fixed set wherever the thief stood.

## 3. What each effect does

- **SMAA, FXAA, MSAA, TAA** smooth jagged edges on bricks, cobbles and roof lines.
  MSAA draws each pixel edge several times. FXAA and SMAA find edges in the finished picture and blur along them;
  SMAA keeps more detail. TAA blends each frame with the last few, which also calms flickering texture detail and the
  noise of SSAO and of the temporal shadow filter. TAA can leave faint trails behind fast motion.
- **SSAO** (screen-space ambient occlusion) darkens corners, creases and the ground where things stand, so props and
  walls look placed, not pasted. It only dims the ambient (sky) light, not torch or moon light.
- **Shadow filter** softens the edge of every shadow. The temporal filter changes its pattern every frame and needs TAA
  to hide the noise.
- **Moon shadow cascades** split the moon shadow into slices by distance (the first ends 12 m away, the last at 60 m).
  More texels and more slices give sharper shadows near the eye.
- **Lamp shadow maps**: the nearest burning torches and braziers cast real shadows. Candles never do.
  A lamp that already casts keeps its shadow until another lamp is a full metre nearer, so shadows do not blink when
  the thief walks between two lamps.
- **Contact shadows** trace short rays in the depth picture and add thin shadows where objects touch the ground.
- **Colour grading** gives the night its look: the whole picture a little bluer and greener (moonlit teal), slightly
  muted shadows, firmer midtones and richer highlights, so the orange torch pools glow against the cool dark.
  Global saturation is lifted by 5 %.
- **Vignette** darkens the screen corners by about 11 % and the middle of the edges by about 6 %. The centre third is
  untouched.
- **Flame flicker**: every flame light swells slowly (about 0.6 Hz) and flutters fast (about 8 Hz, inside the 6 to
  10 Hz of a real flame). The flame cards stretch with the same numbers, so flame and light breathe together. The light
  also rises up to 1.5 cm when the flame is tall and drifts up to 1.2 cm sideways, so lamp shadows tremble. Only the
  rendered light moves. Each lamp is two entities: the steady lamp that the game rules read (light gem, guards,
  dousing, snuffing, autoplay) and the rendered light as its child. The flicker moves the child, so what guards see
  never depends on the frame clock (test `stealth::tests::flame_flicker_never_moves_the_light_the_rules_see`).

## 4. Which camera does what

Two cameras draw each frame (see `rr_game::viewmodel::camera`). They share one picture, and that only works while
both use the same MSAA, so every preset sets the same MSAA on both (test
`both_cameras_always_share_one_msaa_setting`).

| Camera | Gets | Why |
|---|---|---|
| World camera (draws the level) | SSAO, TAA, contact shadows, shadow filter, mist jitter, the depth, normal and motion prepasses they need | These effects need the world's depth, normals or motion. They finish before the weapon is drawn, so the weapon gets no SSAO and leaves no TAA trail. |
| Viewmodel camera (draws the weapon, tonemaps, draws the HUD) | colour grading, vignette, FXAA or SMAA, sharpening | Colour grading is part of the tonemapping pass, which runs on this camera only. FXAA, SMAA and sharpening run after tonemapping and cover the weapon too. The HUD is drawn after all of them and keeps its plain colours. |

`MSAA` is off whenever SSAO or TAA is on, because Bevy supports neither with MSAA.

## 5. Cost

Section 7 has the measured frame rates. The order of cost below is expected from the passes, not measured. Cheapest first:
colour grading (free, part of tonemapping), vignette and FXAA (one full-screen pass each), SMAA (three passes),
SSAO medium, lamp shadow maps (six cube faces per lamp per frame), TAA, SSAO high, contact shadows, 4096 px moon
cascades (256 MB of shadow texture with four cascades).

Expected cost against 0.3.0 (4x MSAA, Gaussian filter, 2048 px moon map with 3 cascades, 3 or 4 fixed lamp shadows).
These are expectations from the list of passes, not measurements:

- `medium` is 0.3.0 with one or two lamp shadow maps fewer (see the table in section 2), so it should be as fast as
  0.3.0 or a little faster.
- `high` draws the same or fewer lamp shadow maps (one fewer in the mansion). It adds SSAO medium with its depth and
  normal prepasses and SMAA, and drops 4x MSAA. SSAO is the largest new cost; dropping MSAA gives some of it back.
- `low` and `ultra` have no 0.3.0 counterpart.

Rule (WISH-033): `high` keeps at least 85 % of the frame rate of version 0.3.0 at the same view, in each of the yard,
warehouse and kitchen views. The mansion view is a reference only (see the views below). `ultra` may cost more.
Both frame rates are measured as described below: this build with `--uncapped`, the `v0.3.0` tag with the
measurement-only patch.
If `high` misses the rule, lower its SSAO to `Low` first, then its lamp shadow count to 2.

### Measure the frame rate

Use this method for every frame-rate figure: the presets of this build, and every comparison with an older build.
Both sides of a comparison are measured the same way.

Terms used below:

- `N1` and `N2`: the frame counts of the short and the long timed run.
- `t1` and `t2`: the wall-clock times of these runs, in seconds.
- `t0`: the start-up time, the median of three runs of 120 frames (plan v0.7.0-look D70). It is an upper bound: the
  runs also draw their first frames. It is given with and without the quit wait (see below); the warm-up check of
  step 5 uses `t0` without the wait.
- FPS: frames per second, `FPS = (N2 - N1) / (t2 - t1)`. Start-up and the first frames are in both runs, so
  they cancel out.

Why `--uncapped`: an offscreen run waits 1/60 s between frames, so it never runs faster than 60 frames per second.
A reading at that cap measures the cap, not the GPU. `--uncapped` removes the wait. It also makes each frame wait
until the GPU has finished drawing it, so the frame rate is how fast the GPU draws, not how fast the CPU queues
frames. In a window `--uncapped` changes nothing: the window follows the screen's refresh rate and no frame waits
for the GPU. So always measure with `--offscreen`. Builds older
than this option (the `v0.3.0` baseline, for example) get a measurement-only patch with the same code. The patch
is never committed.

Since 0.6.1 a run that is told to quit first waits until the shader pipelines are built and its last picture is
saved (BUG-003). With `--uncapped` the frames of that wait keep a pace of 60 per second, so its cap of 600 frames
still lasts about ten seconds. Once the shaders are built the wait takes a few frames, so it is in `t1` and `t2`
alike and cancels out in `t2 - t1`. In the short runs of `t0` it can take seconds, so step 4 takes it out. It is not in the `render:` line of step 10, which is printed
before the wait. `--uncapped` refuses `--screenshot`: the screenshot's own wait for the shaders (section 6) would run uncapped and
its frames would go into the `render:` line.

Conditions for every timed run:

- A release build: `cargo build --release -p rr_game --locked`. Done when the command ends without an error.
- No other build and no other GPU load on the machine. Mains power. The same power profile for all runs. Write it
  down.
- Two builds are compared back to back: A B A B A B (three runs each). The median of each build counts.

Views (`<V>`), the same in every run:

| Name | Options |
|---|---|
| yard | `--spawn 0,0,-6,180,5` |
| mansion | `--mission mansion --spawn 0.25,0,14.3,180` |
| warehouse | `--mission warehouse --spawn -10,0,18,62,6` |
| kitchen | `--mission mansion --spawn 7.5,0,1.0,180,-15` |

The limits bind in the yard, warehouse and kitchen views. The mansion view is a reference only, because patrols
cross it (plan v0.7.0-look section 7a, v0.5.0 D61): it is measured and reported, never a pass or a fail.

`<Q>` is `--quality <low|medium|high|ultra> --uncapped` for this build. It is empty for a patched build without
these options.

1. Set the binary: `BIN=./target/release/rust_and_robbery`.
2. Make one fresh, empty save folder for this binary, for example
   `mkdir -p /tmp/rr-fps && mkdir /tmp/rr-fps/saves-high`. The second `mkdir` fails when the folder already
   exists: then pick a new name. Every run of this binary uses this folder as `<saves>`.
3. Prove that the cap is gone, before any reading of this binary counts. Read the FPS with steps 4 to 9.
   - With `--quality`: `--quality low` in the yard reads at least 70 FPS, and `--quality ultra` in the yard reads
     fewer FPS than `--quality low`. If ultra is not slower, the GPU wait does not work.
   - Without `--quality` (a patched old build): the main menu reads at least 70 FPS. Here `<V>` is
     `--menu main`, and the runs go without `--record` and `--record-every`, so step 8 does not apply:
     `/usr/bin/time -f %e $BIN --offscreen --save-dir <saves> --frames <N> --menu main`.

   Done when the check passes (both parts with `--quality`). If it fails, no reading of this binary is valid: fix
   the option or the patch and prove again.
4. Measure the start-up time `t0` for each view. Run this three times:

   ```sh
   /usr/bin/time -f %e $BIN --offscreen --save-dir <saves> --frames 120 <Q> <V>
   ```

   The last line of the output is the time in seconds. Before it, the run prints its quit wait, for example
   `quit wait: 3 uncounted frames, 0.05 s`. `t0` with the wait is the median of the three times. `t0` without the
   wait is the median of the three times minus their wait seconds. Record both. Done when each view has both figures.

5. Choose `N1`. It must be at least 600, and the `N1` run must take at least 10 s more than `t0`
   (`t1 - t0` at least 10 s, with `t0` without the wait). By then the shaders are built and the scene has settled. In a comparison, the
   faster build sets `N1`, and both builds use the same `N1`.
6. Choose `N2` so that `t2 - t1` is at least 30 s. Both builds use the same `N2`.
7. Run each timed run. Make a fresh, empty folder `<shots>` for each run first. Run it once with `N = N2` and once
   with `N = N1`:

   ```sh
   /usr/bin/time -f %e $BIN --offscreen --save-dir <saves> --record <shots> --record-every <N - 30> --frames <N> <Q> <V>
   ```

   Example, yard, preset `high`, `N = 1200`:

   ```sh
   mkdir /tmp/rr-fps/shots-high-yard-1200
   /usr/bin/time -f %e $BIN --offscreen --save-dir /tmp/rr-fps/saves-high --record /tmp/rr-fps/shots-high-yard-1200 \
     --record-every 1170 --frames 1200 --quality high --uncapped --spawn 0,0,-6,180,5
   ```

   The last line is the time in seconds. Each run saves one picture, the picture of frame `N - 30` (here
   `frame-001170.png`). The run counts its frames from 1, so frame 0 is never saved, and the next multiple of
   `N - 30` is past `N`. Both runs save one picture, so its cost cancels out.
8. Check the scene of each run. Open its picture. The run counts only when it shows the player alive at the
   view's spawn, with no death, caught or menu overlay and no guard on the player. The scene must be the same in
   both builds (the builds may look different; the place and the situation are the same). A run without its
   picture does not count. If a view never stays steady, move its spawn for both builds and record the new spawn.
9. Compute `FPS = (N2 - N1) / (t2 - t1)`. Write it into the table in section 7. Also record `t0` (with and without the wait), `t1`,
   `t2`, `N1`, `N2` and the names of the pictures.
10. Cross-check with the render line. A rendered run that ends by `--frames` or `--screenshot` prints one line at
    the end, for example `render: 540 frames after warm-up in 20.0 s, 27.0 FPS`. It leaves out only the first 60
    frames. An uncapped run passes them in under a second, while the shaders may still be building. So this line is
    a cross-check only: write it next to the timing figure, and note it when it differs from the timing figure by
    more than 5 %. It never decides a limit.

A reading between 58 and 62 FPS is suspect only when the binary has not passed step 3. After step 3 has passed,
every reading of that binary counts.

## 6. Screenshots before and after

Take each picture with the 0.3.0 binary (no `--quality`) and with the new binary for every preset. Same view, same
size (1600 x 900).

```sh
BIN=./target/release/rust_and_robbery
for q in low medium high ultra; do
  $BIN --offscreen --save-dir /tmp/rr-shots --quality $q --screenshot /tmp/rr-shots/yard-$q.png --spawn 0,0,-6,180,5
  $BIN --offscreen --save-dir /tmp/rr-shots --quality $q --screenshot /tmp/rr-shots/hideout-$q.png --spawn -15.6,0,-10.4,55,-22
  $BIN --offscreen --save-dir /tmp/rr-shots --quality $q --screenshot /tmp/rr-shots/mansion-$q.png --mission mansion --spawn 0.25,0,14.3,180
  $BIN --offscreen --save-dir /tmp/rr-shots --quality $q --screenshot /tmp/rr-shots/kitchen-$q.png --mission mansion --spawn 7.5,0,1.0,180,-15
  $BIN --offscreen --save-dir /tmp/rr-shots --quality $q --screenshot /tmp/rr-shots/sword-$q.png --spawn 0,0,-6,180,5 --equip sword --pose rest
done
```

Check each picture:

- The HUD (FPS counter, light gem, subtitles) has the same colours in every preset.
- The sword has smooth edges and no trail or dark halo.
- Corners and the foot of walls are darker with `high` and `ultra` than with `medium`.
- The torch light is warm, the moonlit stone is cool teal, not grey.

The screenshot is asked for at frame 90, so TAA has enough history frames. If the renderer still builds shader
pipelines then, the request waits until two renderer readings in a row show none waiting, at most 600 frames; the run
prints `screenshot hold: N frames` to stderr (WISH-083). Without the wait, the first run of a preset could save a
black world. While the request waits, the world clock stands still, so guards, flames and mist stay as on frame 90
and a picture from a cold shader cache shows the same world as one from a warm cache. What counts frames or real time
runs on: the steps of `--script` and of the bot, and the fades of menus and music. The guards and their path planning
stand still with the fixed-step world. The real time of the first 90 frames can also differ between two runs. The rendered e2e stage
(`scripts/e2e_render.sh`) also takes the yard picture with `low`, `medium` and `ultra` and checks that each is not blank.
It fails a picture run whose output holds `screenshot hold: cap reached`, because such a picture may lack shaders even
when it is not blank.

## 7. Results

This section is the one place for the measured frame rates of the presets.

Status: measured on 2026-12-24 for the 0.7.0 release, on a busy computer and by a shorter method than section 5 (see
"Conditions" below). Compare the columns and the pairs, not the absolute numbers.

Median frame rate (FPS) per view and preset, three runs each. The 0.3.0 column is the median of every run of the
patched `v0.3.0` tag in that view (yard and warehouse 6 runs, kitchen 13). It comes from other runs than the preset
columns, so do not divide one column by the other: the limit below uses pairs of runs.

| View | 0.3.0 | Low | Medium | High | Ultra |
|---|---|---|---|---|---|
| Yard (`--spawn 0,0,-6,180,5`) | 30.6 | 47.1 | 32.7 | 26.4 | 16.7 |
| Warehouse (`--mission warehouse --spawn -10,0,18,62,6`) | 35.3 | 47.4 | 33.2 | 33.3 | 22.6 |
| Kitchen (`--mission mansion --spawn 7.5,0,1.0,180,-15`) | 17.7 | 39.7 | 18.9 | 18.0 | 12.1 |
| Mansion front, reference only (`--mission mansion --spawn 0.25,0,14.3,180`) | not measured | 45.3 | 22.6 | 21.9 | 15.2 |

What the table shows:

- `low` draws 1.4 to 2.2 times as many frames as `high`.
- `medium` gains little over `high`: 24 % in the yard, 5 % or less in the other views.
- `ultra` draws 63 to 69 % of the frames of `high`.
- No median reaches 60 FPS. The floor of 60 FPS at `high` (WISH-047) is the goal of a later release.

### The limits

Each limit is read from pairs: one run of each build, paired in the order they were taken. The result is the median
of the pair ratios.

**WISH-033: `high` keeps at least 85 % of the frame rate of 0.3.0.** Ratio: FPS of `high` / FPS of 0.3.0.

| View | Pairs | Median | Lowest pair | Result |
|---|---|---|---|---|
| Yard | 6 | 94.4 % | 77.4 % (21.2 against 27.4 FPS) | met by the median |
| Warehouse | 6 | 92.1 % | 82.9 % (18.4 against 22.2 FPS) | met by the median |
| Kitchen | 13 | 106.9 % | 83.2 % (19.8 against 23.8 FPS) | met by the median |

The ratio of each pair, in %, by series (series 1; series 2; series 3):

- Yard: 95.6, 94.4, 89.7; 77.4, 97.6, 94.4.
- Warehouse: 93.5, 91.8, 103.1; 82.9, 89.8, 92.5.
- Kitchen: 111.4, 110.3, 106.9; 83.2, 84.2, 114.0; 106.9, 154.5, 84.7, 88.3, 116.0, 110.9, 106.3.

Series 1 ran on an earlier build of the look branch (`8dec414`), not on the code that ships. The 0.7.0 build alone
(series 2 and 3) gives a median of 94.4 % in the yard (3 pairs), 89.8 % in the warehouse (3 pairs) and 106.6 % in
the kitchen (10 pairs). So the limit holds on the shipped code too, but three pairs are few. In every view one pair is
below 85 %.

**WISH-029: the scans cost at most 15 % of the frame rate.** Ratio: FPS with the scans / FPS with
`--generated-textures`, same build. The limit holds when the median is at least 85 %.

| View | Pairs | Median | Lowest pair | Result |
|---|---|---|---|---|
| Yard | 5 | 94.4 % | 90.5 % (30.6 against 33.8 FPS) | met |
| Warehouse | 5 | 97.7 % | 90.9 % (32.8 against 36.1 FPS) | met |
| Kitchen | 5 | 97.6 % | 95.4 % (25.1 against 26.3 FPS) | met |
| Mansion, reference only | 5 | 100.0 % | 95.2 % (27.6 against 29.0 FPS) | — |

Pair ratios in %: yard 97.0, 93.1, 95.6, 90.5, 94.4; warehouse 99.4, 95.0, 97.7, 102.1, 90.9; kitchen 95.5, 95.4,
97.6, 99.2, 115.5; mansion 95.2, 100.0, 101.1, 131.9, 99.3. The build holds all 15 scan sets, so this figure covers
the five sets of WISH-038 too, not only the ten sets of WISH-029. That is stricter than the plan asked.

**WISH-038: the five new sets add at most 5 % frame time.** Ratio: FPS after the five sets / FPS before them. The
limit holds when the median is at least 95.2 % (1 / 1.05).

| View | Pairs | Median | Frame time | Lowest pair | Result |
|---|---|---|---|---|---|
| Yard | 5 | 96.3 % | +3.9 % | 73.6 % (23.4 against 31.8 FPS) | met by the median |
| Warehouse | 5 | 99.4 % | +0.6 % | 95.3 % (32.4 against 34.0 FPS) | met |
| Kitchen | 5 | 98.0 % | +2.0 % | 91.5 % (22.6 against 24.7 FPS) | met by the median |
| Mansion, reference only | 5 | 100.0 % | +0.0 % | 97.9 % (27.9 against 28.5 FPS) | — |

Pair ratios in %: yard 96.3, 73.6, 92.6, 100.6, 99.1; warehouse 95.3, 99.4, 105.0, 101.2, 99.1; kitchen 93.8, 99.2,
114.4, 98.0, 91.5; mansion 97.9, 100.0, 99.6, 102.6, 108.5.

How to read the limits: by the median, every limit is met in every view where it binds. Single pairs spread widely:
one yard pair of WISH-038 shows 36 % more frame time, and the next pair 1 % less. With five to thirteen pairs and this
spread, a change of a few percent either way goes unseen. The yard figure of WISH-038 (+3.9 %) is close to its limit.

### Conditions

- Where: NVIDIA RTX A2000 8GB Laptop GPU, driver 620.85.02. The GPU clock was read once, at 607 MHz (an idle
  reading). 1600 × 900, `--offscreen`, `--uncapped`.
- When: the runs of the 0.7.0 release build (the presets, series 2 and 3) on 2026-12-24, 03:45 to 05:25 Berlin, on a
  busy computer: other programs used it the whole time (load average 13 to 42). Single runs of one build in one view
  spread by up to a factor of two (warehouse, `low`: 20.6 to 47.5 FPS).
- Series 1, the scans and the five sets: their record gives no time and no load. The scan runs were done before
  03:21, when the look review record took their medians; that record says other programs used the computer then too.
- Presets: the 0.7.0 release build (the version bump on `b500344`),
  `--offscreen --quality <preset> --uncapped --frames 600`. Each figure is the FPS of the `render:` line, which leaves out
  the first 60 frames. Three rounds, all presets in turn.
- 0.3.0: the `v0.3.0` tag with the measurement-only patch, against `--quality high --uncapped`, in turns. The
  patched build prints no `render:` line, so both sides are timed by the clock: FPS = frame difference / time
  difference of a run of 200 frames and a run of 600 or 700 frames, with the quit wait taken out. Series 1 ran on
  `8dec414`; series 2 and series 3 (the kitchen only, 7 pairs) on the 0.7.0 release build.
- Scans: `8dec414`, with and without `--generated-textures`, five runs each. The runs with the scans give the same
  medians as the "after" column of the [look review record](../reviews/v0.7.0-look.md), section 4: the `render:` line
  of `--quality high --uncapped --frames 600` runs.
- Five sets: the build with the first ten scan sets (`b131533`) against the commit that adds the five sets
  (`e6b6f5c`), five runs each, `--quality high --uncapped`. Commits between the two are part of the difference.

How this differs from section 5:

- The preset figures use the `render:` line, which section 5 calls a cross-check only; the scans most likely too (see
  above).
- The preset runs saved no picture, so the scene check of step 8 was not made for them.
- The short run of the 0.3.0 pairs has 200 frames, not at least 600, and `t0`, `t1`, `t2` are not recorded per run.
- The cap-gone check of step 3 asks for at least 70 FPS with `low` in the yard. The runs read 64.5, 47.1 and 42.5, so
  the check did not pass on this busy computer. What does hold: `ultra` is slower than `low` in every view, and no
  median sits at 60.
- The runs are single runs in turn, not the A B A B A B triples of section 5, and the machine was not quiet.

So the figures above are good for comparing columns and pairs taken at the same time. They are not the speed of the
game on a quiet computer. A rerun by the full method of section 5 on a quiet machine is a follow-up.

## 8. Left out, and why

| Effect | Decision | Reason |
|---|---|---|
| Screen-space reflections (wet cobbles) | Not used | Bevy 0.20.1 draws them only with deferred rendering, and only on surfaces with a perceptual roughness below about 0.6. The level materials are rough (0.9 to 1.0, set in `textures/mod.rs`, which the scanned-texture work replaces). Reflections would cost a deferred pipeline and show nothing. Revisit when the scanned textures bring roughness maps with wet patches. |
| Film grain | Not used | Bevy 0.20.1 has no film grain. A custom shader would need its own rendered checks before it could be trusted, and an untested shader is not acceptable. |
| Soft (PCSS) lamp shadows | Not used | They need the `experimental_pbr_pcss` Bevy feature, which is experimental. |
| Chromatic aberration, lens distortion | Not used | Available, but they would make a grounded, believable night look like a camera, not like eyes. |

## 9. Tuning of the look (WISH-083)

A picture review of the four views (yard, mansion, warehouse, kitchen) at `high` found the weaknesses below. Each fix
has a test that pins its value or rule. The full list, with the old and new values and the places for the pictures,
is in the [review record](../reviews/v0.7.0-look.md).

| Weakness | Fix | Test |
|---|---|---|
| Torches and braziers shadowed the ground with their own bracket, pole or bowl (a black disc of about 1.3 m under a brazier) | The fittings of a lamp with a shadow map cast no shadow: `PropKind::casts_shadow` is false for torch and brazier; the iron arms and poles of torches are built as fittings. Trade-off: a fitting then casts no shadow from any light, so braziers, torches and their arms also lose their moon shadow and the shadows of nearby lamps. They are small and stand in their own light, so this costs less than the black disc did. Candle stands keep their shadows, because candles have no shadow maps | `models::tests::lamp_fittings_cast_no_shadow_and_furniture_does`, `level::blueprint::tests::torch_arms_cast_no_shadow_and_every_other_box_does`, `mission_level::tests::torch_brackets_and_poles_cast_no_shadow_and_the_rest_does` |
| Lawn read as grey concrete; plaster outshone the torch pools | Scan tints: ground and grass `(0.70, 0.72, 0.62)` (albedo 0.28 to about 0.13), earth `(0.68, 0.62, 0.54)`, plaster `(0.86, 0.82, 0.74)` (0.51 to about 0.33). Only the scans change: the painted plaster of `--generated-textures` keeps its tint `(0.97, 0.93, 0.85)` and its albedo of about 0.256 | `textures::tests::lawn_and_plaster_scans_land_on_believable_albedos`, `mission_level::look::tests::scanned_lawn_earth_and_plaster_land_on_believable_albedos`, `mission_level::look::tests::painted_plaster_keeps_its_albedo_and_only_the_scan_is_darkened` |
| Blue cast like day-for-night, also indoors | Moon `(0.64, 0.73, 0.95)`, ambient `(0.57, 0.63, 0.80)`: the same brightness, blue/red 2.42 and 2.12. That is about half way between 0.6.1 (2.92 and 2.63) and a first, greyer try (2.00 and 1.70), which turned moonlit plaster and stone greenish grey and weakened the contrast of cold moon and warm fire | `level::tests::moon_and_ambient_are_cool_but_not_day_for_night` |
| Guard lines hard to read over lit cobbles | A dark shadow (1.5 px, 85 %) under the bark, prompt, notice and status lines | `hud::tests::bare_hud_lines_carry_a_dark_shadow` |
| Vignette crushed the sky corner | Intensity 0.3 to 0.2 | `graphics::tests::the_vignette_is_subtle` |
| Leaves and needles read as black blobs | About 40 % lighter leaf tints | `textures::tests::leaves_are_light_enough_to_show_their_shape`, `mission_level::look::tests::foliage_is_light_enough_to_show_its_shape` |
| Mist patches showed as flat-topped slabs with hard sides, later as glowing flat ellipses beside lamps | The mist's top and rim wander with noise, the rim fades over most of the radius, the mist fades in at the ground, lumps leave holes, the patches are thin, and patches beside a burning torch or brazier scatter less light; see below | `mist::tests` |
| Lit windows looked like stickers | The glow shows the painted plaster as a curtain, raised by 3.28 so its mean is the old glow | `mission_level::look::tests::a_lit_window_glows_through_a_curtain_as_bright_as_before` |
| Roofs and trees melted into the sky | The horizon glow is about 2.5 times stronger | `sky::tests::the_low_sky_glows_enough_for_roofs_and_trees_to_stand_out` |
| The first run of a preset could save a black picture | The screenshot request waits for the shader pipelines (section 6) | `cli::tests::a_due_screenshot_waits_for_two_quiet_readings`, `bootstrap::tests::a_due_screenshot_waits_for_the_pipelines_while_the_frames_count_on` |
| The lawn met the paving in one ruler-straight line | 18 low kerb stones (5 cm high, 14 cm wide) along the yard's paths where they meet open ground; looks only | `level::blueprint::tests::the_yard_paths_are_edged_with_kerb_stones_that_change_no_rule`, `level::tests::kerb_stones_spawn_as_fine_detail_and_nothing_else_does`, `graphics::tests::fine_detail_is_hidden_at_low_and_shown_above` |

**Why the mist showed slabs.** Bevy 0.20.1 applies the density texture: its fog pass picks the textured pipeline
whenever the image is on the GPU and multiplies each step's density by the texture (`volumetric_fog.wesl`). But the
old density was zero only on a flat plane (the top of the box) and on an upright cylinder; the noise only scaled the
amount inside. Bevy also dims the light of each step by `exp(-density × bounding radius × (absorption + scattering))`,
so mist at a tenth of the density still glows about a quarter as brightly as the thick middle. With `MIST_LIGHT` 12
beside a brazier, even the thin edge shone, and the eye saw the outline of the zero surface: a flat-topped cylinder.
The density has a top that wanders between 0.45 and 0.92 of the box height and a rim that wanders between 0.6 and
0.95 of the half width. The first try stopped there, and the pictures still showed glowing flat ellipses beside the
lamps: an even orange body with a clear lower edge. The glow of one fog step is about `d · exp(−d · R · 0.54)` for a
density `d` and the box radius `R` (about 3.7 m). From `d` = 0.25 on it hardly grows, so every part of a patch
thicker than that glowed alike, and the edge where it ended showed. The second step:

- **Thin patches.** `DENSITY_SCALE` 0.3 scales every patch, so the thickest mist stays at about 0.2 or below. There the glow
  follows the density, and the shades of the lumps and the soft rim show.
- **Holes.** The lumps go from a hole to full mist between noise values 0.38 and 0.68 (`LUMP_EDGES`), so at least
  15 % of the middle is a hole and 15 % is thick.
- **A wide soft rim.** The rim fade starts at a tenth of the rim radius (`RIM_SOFT`), so half way out about half of
  the mist is left, and at 90 % at most 5 %.
- **No cut at the ground.** The box reaches 0.2 m below the ground. The mist fades in around the ground
  (`GROUND_Y`, `GROUND_FADE`): about half at the ground (0.42 to 0.70 for the patches of 1.1 to 0.8 m), full 0.12 of the box height above it. The top fade starts there.
- **Less light beside lamps.** `mist_light` gives a patch with a burning torch or brazier over it, or within 1 m of
  its rim, 0.4 of `MIST_LIGHT` (`LAMP_DIM`), rising softly to the full light at 6 m. A doused lamp or a candle
  does not dim it. Brightness scales linearly with this light.

The cost on the graphics card does not change: the same number of patches, one 32 × 16 × 32 texture, 24 steps, and the
light is a value the fog pass already reads. `animate_mist` finds the nearest lamp on the CPU, a few dozen distances
per frame. The rendered result is not verified on this machine.

What guards see and the light gem do not change: they read the steady `GameLight` and `rr_core::light`, and no file of
`rr_core` changed (tests `stealth::tests::flame_flicker_never_moves_the_light_the_rules_see`,
`mission_level::tests::the_kitchen_fire_lights_the_kitchen_but_not_the_walnut_tree_route`). The 18 kerb boxes
are fine detail (`graphics::FineDetail`): `low` hides them, so it draws no new mesh. Two small fixed costs stay at
every preset, because they are the fixes themselves: the text shadow of four HUD lines and the curtain texture read of
the lit windows.
