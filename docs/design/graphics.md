# Graphics presets and the post-processing stack

Purpose: describe the four graphics presets, what each effect does, where it runs, what it costs, and how to check
the result. Owner wish: WISH-033, 2026-12-11, see [owner wishes](../decisions/0002-owner-wishes.md).
Code: `rr_game::graphics` (presets and the systems that apply them), `rr_game::level` (flame flicker and light
jitter), `rr_game::viewmodel::camera` (the second camera).

## 1. Choose a preset

1. Start the game with `--quality low`, `--quality medium`, `--quality high` or `--quality ultra`.
   Without the option the game uses `high`.
2. Look at the FPS counter in the upper-left corner. If it stays below 30 in the yard, try the next lower preset.

The preset is not saved. There is no settings file yet, and the player profile holds campaign progress only.
Pass the option on every start. `--headless` draws nothing, so it refuses `--quality` (exit code 2). A wrong name stops the game with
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
- **Vignette** darkens the screen corners by about 17 % and the middle of the edges by about 10 %. The centre third is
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

The numbers are not measured yet (see section 7). Expected order of cost, cheapest first:
colour grading (free, part of tonemapping), vignette and FXAA (one full-screen pass each), SMAA (three passes),
SSAO medium, lamp shadow maps (six cube faces per lamp per frame), TAA, SSAO high, contact shadows, 4096 px moon
cascades (256 MB of shadow texture with four cascades).

Expected cost against 0.3.0 (4x MSAA, Gaussian filter, 2048 px moon map with 3 cascades, 3 or 4 fixed lamp shadows):

- `medium` is 0.3.0 with one or two lamp shadow maps fewer (see the table in section 2), so it should be as fast as
  0.3.0 or a little faster.
- `high` draws the same or fewer lamp shadow maps (one fewer in the mansion). It adds SSAO medium with its depth and
  normal prepasses and SMAA, and drops 4x MSAA. SSAO is the largest new cost; dropping MSAA gives some of it back.
- `low` and `ultra` have no 0.3.0 counterpart.

Rule (WISH-033): `high` keeps at least 85 % of the frame rate of version 0.3.0 at the same view. `ultra` may cost more.
If `high` misses the rule, lower its SSAO to `Low` first, then its lamp shadow count to 2.

### Measure the frame rate

A rendered run that ends by `--frames` or `--screenshot` prints one line at the end, for example
`render: 540 frames after warm-up in 20.0 s, 27.0 FPS`. The first 60 frames are left out while shaders compile.
Offscreen runs are capped at 60 frames per second.

1. Build: `cargo build --release -p rr_game`.
2. For each preset and view, run:

   ```sh
   ./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-fps --frames 660 --quality high --spawn 0,0,-6,180,5
   ./target/release/rust_and_robbery --offscreen --save-dir /tmp/rr-fps --frames 660 --quality high --mission mansion --spawn 0.25,0,14.3,180
   ```

3. Read the last line. Write the FPS into the table in section 7.
4. For the 0.3.0 baseline, build the tag `v0.3.0` (it has no FPS line). Time two runs of the old binary and subtract,
   so start-up cancels out: `/usr/bin/time -f %e <binary> --offscreen --save-dir /tmp/rr-fps --frames 1260 <view>`
   and the same with `--frames 660`. FPS = 600 / (time of 1260 frames - time of 660 frames).
   Measure the new build the same way once, to check that both methods agree.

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

The screenshot is taken at frame 90, so TAA has enough history frames. The rendered e2e stage
(`scripts/e2e_render.sh`) also takes the yard picture with `low`, `medium` and `ultra` and checks that each is not blank.

## 7. Results

Status: pending measurement on a machine with a GPU.

| View | 0.3.0 | Low | Medium | High | Ultra |
|---|---|---|---|---|---|
| Yard (`--spawn 0,0,-6,180,5`) | about 21 to 27 (HUD counter) | pending | pending | pending | pending |
| Mansion front (`--mission mansion --spawn 0.25,0,14.3,180`) | about 21 to 27 (HUD counter) | pending | pending | pending | pending |

## 8. Left out, and why

| Effect | Decision | Reason |
|---|---|---|
| Screen-space reflections (wet cobbles) | Not used | Bevy 0.20.1 draws them only with deferred rendering, and only on surfaces with a perceptual roughness below about 0.6. The level materials are rough (0.9 to 1.0, set in `textures/mod.rs`, which the scanned-texture work replaces). Reflections would cost a deferred pipeline and show nothing. Revisit when the scanned textures bring roughness maps with wet patches. |
| Film grain | Not used | Bevy 0.20.1 has no film grain. A custom shader would need its own rendered checks before it could be trusted, and an untested shader is not acceptable. |
| Soft (PCSS) lamp shadows | Not used | They need the `experimental_pbr_pcss` Bevy feature, which is experimental. |
| Chromatic aberration, lens distortion | Not used | Available, but they would make a grounded, believable night look like a camera, not like eyes. |
