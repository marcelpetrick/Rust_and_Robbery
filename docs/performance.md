<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Performance records

This page keeps one section per profiling run (WISH-046). A run follows each stream merge that changes rendering, and at the latest every five commits. The rule of the
current plan says which merges: `AGENTS.md`, plan decision D60 in `plans/v0.5.0.md`, and since v0.6.0 decision D69 in
`plans/v0.6.0.md` (renamed to `plans/v0.7.0-look.md` on 2026-12-22). Since v0.8.0 decision D13 in `plans/v0.8.0.md`
applies (from P8; every run passes `--quality`).

How to read a section:

- **Self share:** the part of all CPU samples that fell inside the function itself.
- **Steady state:** the last 70 % of the run, after loading and the first frames.
- **Capped:** the game waits for the 60 FPS frame limit. Frame times from a capped run show the limit, not the
  speed of the game. They are never compared with an uncapped run.

## P1: after the foliage merge (2026-12-12)

Deviation from D60: P1 to P3 time one run per view, not the median of three, and work the start-up out as t1 − 600/FPS
instead of timing a `--frames 1` run, because a `--frames 1` run crashes or hangs in every build (F-B3a, see B3 below).
Their frame rates are capped readings and only show that the game holds the cap; the profile shares do not depend on them.

### Conditions

| Item | Value |
|---|---|
| Measured commit | `3e61774` on `rc/v0.5.0` (models2 and foliage merged), clean detached checkout |
| Binary | release build with line tables: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release -p rr_game --locked`, `Cargo.toml` unchanged |
| Binary SHA-256 | `2c179c4e98d7c4308ef152854e0d4593e66e847b4f4ba78bd64b77a1a1b0159d` |
| Machine | Intel Core i9-12900H (hybrid: P-cores and E-cores), NVIDIA RTX A2000 8 GB Laptop GPU, driver 620.70.06, Linux 7.3.4 |
| Profiler | `perf` 7.3.4, `kernel.perf_event_paranoid` = 2 (unchanged) |
| Command | `perf record -e cycles:u -F 499 --call-graph dwarf --user-callchains -o <view>.data -- <bin> --offscreen --save-dir <empty dir> --frames 1900 <view options>` |
| Report | `perf report --stdio --no-children` and `--children`, `--time 30%-100%`; both CPU core types summed by sample count |
| Frame limit | capped (60 FPS); `--uncapped` reaches this branch in v0.6.0 |

Deviation from D60: `perf record` without `-e cycles:u --user-callchains` fails with "Failure to open any events
for recording". With `perf_event_paranoid` = 2 a normal user may not sample kernel call chains. The run therefore
samples user space only. The setting was not changed.

Views (plan section 8a):

| View | Options |
|---|---|
| yard | `--spawn 0,0,-6,180,5` |
| mansion | `--mission mansion --spawn 0.25,0,14.3,180` |
| warehouse | `--mission warehouse --spawn -10,0,18,62,6` |

### Where the CPU time goes (steady state)

| Thread | yard | mansion | warehouse |
|---|---|---|---|
| Task pool workers (`Compute Task Pool`) | 64.6 % | 61.8 % | 62.1 % |
| Driver thread (`[vkrt] Analysis`, NVIDIA) | 15.7 % | 19.6 % | 19.0 % |
| Render thread | 17.0 % | 15.1 % | 15.4 % |
| Main thread | 2.4 % | 3.2 % | 3.1 % |

Inclusive shares per function are left out of this run. With user-space sampling about 40 % of the samples carry
no call chain, because the stack walk stops in the driver, which has no symbols. Inclusive numbers per function
would be too low. Per thread, every sample counts once.

### Top ten by self share (steady state, both core types)

| Function or library | yard | mansion | warehouse |
|---|---|---|---|
| NVIDIA driver code (no symbols) | 18.1 % | 16.7 % | 16.1 % |
| `memset` in libc, called from the driver | 12.5 % | 10.7 % | 10.7 % |
| other libc code without symbols | 8.6 % | 8.1 % | 7.1 % |
| `clock_gettime` (vDSO), driver thread | 5.7 % | 7.1 % | 6.9 % |
| `memcpy` in libc | 5.0 % | 4.3 % | 4.9 % |
| `pthread_rwlock_unlock` and `_wrlock`, driver thread | 7.0 % | 8.4 % | 8.4 % |
| Bevy task executor (`ConcurrentQueue::pop`, `tick_executor`, `steal`, `sleep`) | 5.9 % | 5.0 % | 6.1 % |
| Bevy system calls (`run_unsafe`) | 2.4 % | 2.2 % | 2.5 % |
| Bevy frustum test (`Frustum::intersects_obb`) | < 0.5 % | 1.9 % | 1.6 % |
| `malloc` and `free` | 1.7 % | 1.6 % | 1.7 % |

The game's own code (`rr_game`, `rr_core`) takes 0.8 % (yard), 1.3 % (mansion) and 1.0 % (warehouse). Its
largest single function is `rr_core::light::Aabb::blocks_segment` (the light ray test) at 0.24 % in the mansion.

### Hot spots and what happens to them

| # | Hot spot | Decision |
|---|---|---|
| H1 | Driver work with `memset` and `memcpy`, about 35 % of the CPU | Not in the game's code. A likely cause is buffer uploads each frame. Follow-up for the perf stream of v0.7.0: measure the bytes written to the GPU per frame and cut them where the game causes them. |
| H2 | Driver thread waits on locks and the clock, about 14 % | Inside the NVIDIA driver. Recorded only. |
| H3 | Task pool workers poll for work, about 6 % | Expected while the game waits for the frame limit. Check again uncapped in v0.6.0. |
| H4 | Frustum test per entity, up to 1.9 % in the mansion | Grows with the number of mesh entities (the models2 furniture). Under 2 % and capped; follow-up for v0.7.0: merge static props into fewer meshes. |
| H5 | Game code at most 1.3 % | No fix needed. |

No hot spot is in this batch's code, so no fix commit follows this run.

### Frame times and start-up (capped)

Timing method of D29: FPS = (N2 − N1) / (t2 − t1), with N1 = 600 and N2 = 1800 frames, same binary, no profiler.
Start-up is t1 − N1 / FPS: the time before the first frame.

| View | t1 (600 frames) | t2 (1800 frames) | FPS | Frame time | Start-up |
|---|---|---|---|---|---|
| yard | 11.24 s | 31.32 s | 59.76 (capped) | 16.73 ms | 1.20 s |
| mansion | 11.56 s | 31.64 s | 59.76 (capped) | 16.73 ms | 1.52 s |
| warehouse | 11.34 s | 31.42 s | 59.76 (capped) | 16.73 ms | 1.30 s |

In the first 30 % of each run, texture generation (`rr_game::textures::noise::value_noise_xy`) is the largest
game function, at 2.4 % of the samples. After start-up it takes less than 0.1 %.

## P2: after the models2-fixtures merge (2026-12-12)

Same machine, profiler, command, views and reading as P1. Only the commit and the binary differ.

| Item | Value |
|---|---|
| Measured commit | `00bc4f3` on `rc/v0.5.0` (models2, foliage and models2-fixtures merged) |
| Binary SHA-256 | `091050cf1f1da6a66c78681127a83478f41f5a98b61bac69fb2220ea737b9243` |
| Frame limit | capped (60 FPS) |

### CPU time by thread (steady state)

| Thread | yard | mansion | warehouse |
|---|---|---|---|
| Task pool workers | 60.6 % | 61.9 % | 62.9 % |
| Driver thread (`[vkrt] Analysis`) | 20.6 % | 19.2 % | 18.5 % |
| Render thread | 16.1 % | 15.9 % | 15.3 % |
| Main thread | 2.4 % | 2.6 % | 3.0 % |

### Top ten by self share (steady state, both core types)

| Function or library | yard | mansion | warehouse |
|---|---|---|---|
| libc without symbols (mostly `memset` and `memcpy` from the driver) | 24.3 % | 21.0 % | 22.5 % |
| NVIDIA driver code (no symbols) | 17.5 % | 17.3 % | 15.9 % |
| `clock_gettime` (vDSO), driver thread | 7.7 % | 7.1 % | 7.3 % |
| `pthread_rwlock_unlock` and `_wrlock`, driver thread | 9.4 % | 8.2 % | 7.7 % |
| Bevy task executor (`pop`, `tick_executor`, `poll`) | 4.7 % | 4.0 % | 5.3 % |
| Bevy system calls (`run_unsafe`) | 2.3 % | 2.4 % | 2.5 % |
| Drop glue (freeing per-frame data) | 1.8 % | 1.8 % | 1.7 % |
| Bevy frustum test (`Frustum::intersects_obb`) | < 0.5 % | 1.9 % | 1.5 % |
| `malloc` | 1.0 % | 1.1 % | 1.2 % |
| Thread start-up frames (`__rust_begin_short_backtrace`) | 1.1 % | 1.1 % | 1.1 % |

The game's own code takes 0.9 % (yard), 1.2 % (mansion) and 1.2 % (warehouse). Its largest function is still
`rr_core::light::Aabb::blocks_segment` at 0.23 % in the mansion.

### Hot spots

No new hot spot. The fixtures (beds, doors, ladders, ropes, pots, shelves) do not show in the profile: the frustum test
in the mansion stays at 1.9 %, as in P1. H1 to H5 of P1 stand unchanged.

### Frame times and start-up (capped)

| View | t1 (600 frames) | t2 (1800 frames) | FPS | Frame time | Start-up |
|---|---|---|---|---|---|
| yard | 11.20 s | 31.33 s | 59.61 (capped) | 16.77 ms | 1.13 s |
| mansion | 11.44 s | 31.55 s | 59.67 (capped) | 16.76 ms | 1.38 s |
| warehouse | 11.21 s | 31.30 s | 59.73 (capped) | 16.74 ms | 1.17 s |

## P3: after the guards2 merge (2026-12-12)

Same machine, profiler, command, views and reading as P1.

| Item | Value |
|---|---|
| Measured commit | `0ae4fe5` on `rc/v0.5.0` (all four streams of v0.5.0 and the B8 test merged) |
| Binary SHA-256 | `69e501015b58f057f897c1e3c2ea1e787a426cfb93e0ccbbfd36d77c5ebaad4e` |
| Frame limit | capped (60 FPS) |

### CPU time by thread (steady state)

| Thread | yard | mansion | warehouse |
|---|---|---|---|
| Task pool workers | 62.0 % | 62.1 % | 62.6 % |
| Driver thread (`[vkrt] Analysis`) | 18.6 % | 19.0 % | 18.6 % |
| Render thread | 16.6 % | 15.8 % | 15.0 % |
| Main thread | 2.5 % | 2.7 % | 3.3 % |

### Top ten by self share (steady state, both core types)

| Function or library | yard | mansion | warehouse |
|---|---|---|---|
| libc without symbols (mostly `memset` and `memcpy` from the driver) | 24.3 % | 21.2 % | 22.5 % |
| NVIDIA driver code (no symbols) | 17.7 % | 16.7 % | 15.7 % |
| `clock_gettime` (vDSO), driver thread | 7.4 % | 6.6 % | 7.3 % |
| `pthread_rwlock_unlock` and `_wrlock`, driver thread | 8.1 % | 8.6 % | 8.2 % |
| Bevy task executor (`pop`, `tick_executor`, `poll`) | 5.0 % | 5.1 % | 4.8 % |
| Bevy system calls (`run_unsafe`) | 2.4 % | 2.3 % | 2.6 % |
| Drop glue (freeing per-frame data) | 1.8 % | 1.7 % | 1.8 % |
| Bevy frustum test (`Frustum::intersects_obb`) | < 0.5 % | 1.9 % | 1.6 % |
| `malloc` and `free` | 1.9 % | 1.1 % | 0.9 % |
| Thread start-up frames (`__rust_begin_short_backtrace`) | 1.1 % | 1.1 % | 1.1 % |

The game's own code takes 0.9 % (yard), 1.5 % (mansion) and 1.2 % (warehouse). The guard models add about 0.3 points
in the mansion. Its largest function is still `rr_core::light::Aabb::blocks_segment` at 0.26 % in the mansion.

### Hot spots

No new hot spot. The guards' new bodies, peg legs and poses do not reach the top ten. H1 to H5 of P1 stand unchanged.

### Frame times and start-up (capped)

| View | t1 (600 frames) | t2 (1800 frames) | FPS | Frame time | Start-up |
|---|---|---|---|---|---|
| yard | 11.17 s | 31.50 s | 59.03 (capped) | 16.94 ms | 1.01 s |
| mansion | 11.44 s | 31.59 s | 59.55 (capped) | 16.79 ms | 1.37 s |
| warehouse | 11.22 s | 31.43 s | 59.38 (capped) | 16.84 ms | 1.12 s |

### Models cost, uncapped (batch check B3)

What is compared: the models alone (models2, fixtures and guards2 merged on `v0.4.0`, with the synthesis-limit test,
without foliage) against `v0.4.0` with the same test. Both carry the measurement patch that lifts the frame cap and
waits for the GPU each frame (patch SHA-256 `fed9f8297df41752f16c349cae13ec0ed90c3d05d7ff03bb38c7498a75cfa19a`;
binaries `3ed8ad4c…` baseline and `66a068db…` models).

How (D29, D36, D39, D42): mains power, no build and no other GPU load, runs alternating A B A B A B. Each run has its own
empty save folder and records its first frame and frame N − 30. N1 = 900 and N2 = 2700 frames. FPS = 1800 / (t2 − t1); the
median of three counts. t0 comes from a 120-frame run, which is an upper bound for the time to the first frame; a
`--frames 1` run crashes or hangs in every build, `v0.4.0` included (follow-up F-B3a below).

**Kitchen view** (`--mission mansion --spawn 7.5,0,1.0,180,-15`): this view counts. All twelve pictures show the same
still scene: the player alive at the spawn, no guard, no overlay.

| Round | Build | t0 (bound) | t1 | t2 | FPS |
|---|---|---|---|---|---|
| 1 | baseline | 3.74 s | 20.85 s | 71.15 s | 35.79 |
| 1 | models | 4.55 s | 26.88 s | 79.37 s | 34.29 |
| 2 | baseline | 4.28 s | 26.96 s | 78.48 s | 34.94 |
| 2 | models | 4.57 s | 27.97 s | 79.8 s | 34.73 |
| 3 | baseline | 4.8 s | 27.32 s | 83.81 s | 31.86 |
| 3 | models | 4.14 s | 22.67 s | 76.17 s | 33.64 |

Median: baseline 34.94 FPS, models 34.29 FPS. Cost of the models: **1.86 %** (limit 10 %, WISH-024):
pass. The worst pairing (slowest models run against the fastest baseline run) gives
6.0 %, still below the limit. t1 − t0 is at least 16 s
in every run (D39 asks for 10 s).

**Mansion gate view** (`--mission mansion --spawn 0.25,0,14.3,180`): shown for reference only. Patrolling guards walk
through the view at different places in each run, so the scene is not steady (D42) and the view was replaced by the
kitchen. Medians: baseline 49.93 FPS (49.93, 45.66, 50.21), models 49.22 FPS
(45.6, 51.46, 49.22), cost 1.42 %.

**Cap-gone proof (D31, amended by D61 in `plans/v0.5.0.md`).** The main menu reads 46 to 50 FPS with both patched
builds, not the 70 FPS that D31 asked for; the menu itself costs that much. The proof comes from the runs above: each run
logs the time of its two pictures, frame 0 and frame 870. Between them the baseline ran at 63.4 FPS (`A-r1-n900`, mansion
gate view) and the models build at 63.1 FPS (`B-r2-n900`). A build held by the 60 FPS cap cannot pass 60 FPS over 870
frames, so neither binary is capped. An earlier single-run reading (3.0 %, two runs per build, no alternation) is
replaced by this section.

**How firm the figure is.** The pass rests on the medians. The exact figure is below the noise: the baseline runs spread
by 12 %, and two kitchen runs started fast: `KA-r1` ran its first 870 frames at 46.9 FPS and then 38.7 FPS, `KB-r3` at 42.6 and then 36.3 FPS. `KA-r3` ran its long run slower than its short one (32.8 against 34.8 FPS). Worked back by the timing method, these three runs give a negative start-up. Read from the N2 runs alone, the cost
is about 1.1 % by medians and 10.9 % for the worst pairing. Limits of the comparison: the models binary (`48c8bd4`, a
scratch merge of the stream tags) lacks the later review fixes, among them `c5f5dc2` (at most two more pot meshes in
this view) and the models2 seam fixes; and no guard is in sight in the kitchen, so the guard bodies are not in the figure.
The gate view, with guards, reads 1.42 %, which is a rough hint only. Power profile `balanced` on mains for all runs.
The pictures are `K{A,B}-r{1,2,3}-n{900,2700}/shots/frame-*.png` in the coordinator's scratch folder (not kept in the
repository).

Capped readings in the kitchen view (D29, 600 and 1800 frames): `v0.4.0` release 58.51 and 58.79 FPS; rc at `7cac65a`
53.50, 56.63 and 58.57 FPS. The kitchen was already close to the 60 FPS limit in 0.4.0, and rc reads a little lower,
with a wider spread. WISH-047 (60 FPS on High, v0.8.0) should use the kitchen as one of its check views. An earlier single-run reading (3.0 %, two runs per build, no
alternation) is replaced by this section.

Follow-up F-B3a (v0.6.0): every build crashes (exit 139) or hangs when it is told to quit after 1 or 5 frames
(`--frames 1`, `--frames 5`); 120 frames work. The game quits while it still loads, and the GPU driver is likely
involved. It affects only test runs and is older than 0.5.0.

## P3a: before the 0.5.0 bump (2026-12-12)

Same method as P1. Measured commit `006f256` on `rc/v0.5.0` (binary SHA-256
`2c9720c2a697dd42e29cecc1de317d2a37b637e6edcbc445825186b4aae7cf6d`). Every commit since P3 changes only documentation, so
the game code is that of P3; this run checks that nothing else changed.

| View | Own code | Workers | Driver thread | Render thread | Main thread | FPS (capped) | Start-up |
|---|---|---|---|---|---|---|---|
| yard | 0.91 % | 60.1 % | 20.5 % | 16.0 % | 3.1 % | 59.29 | 1.06 s |
| mansion | 1.34 % | 62.9 % | 18.1 % | 15.8 % | 2.8 % | 59.52 | 1.33 s |
| warehouse | 1.23 % | 64.3 % | 16.5 % | 15.5 % | 3.3 % | 59.41 | 1.13 s |

The top ten are those of P3, in the same order within 0.5 points. No new hot spot.

## P3b: before the 0.5.1 bump (2026-12-12)

Same method as P1 (capped at 60 FPS, `--offscreen`, 1900 frames under `perf`, FPS from the 600 and 1800 frame runs).
Measured commit `ab19cb2` on `rc/v0.5.1` (binary SHA-256
`1248dc09b44f881713a11034c944f6eea5e3ca3cb55c4a835a1d295e0d978ddf`), with the sound and starting-gear fixes merged. A
sound device was present: the sound now plays (P3a ran a silent build), and the audio output thread `cpal_alsa_out`
shows up in the profile.

| View | Own code | Audio output thread (samples) | FPS (capped) | P3a FPS | Change | Start-up |
|---|---|---|---|---|---|---|
| yard | 0.84 % | 27 of 21210 (0.13 %) | 59.08 | 59.29 | −0.35 % | 1.03 s |
| mansion | 1.20 % | 4 of 20370 (0.02 %) | 59.26 | 59.52 | −0.44 % | 1.30 s |
| warehouse | 1.39 % | 23 of 15883 (0.14 %) | 59.49 | 59.41 | +0.13 % | 1.15 s |

Every figure is within 3 % of P3a (WISH-046, plan v0.5.1 D7). The top ten are those of P3a: the C library, the
graphics driver, the clock calls and the task scheduler's locks. The synthesis of the sounds (`rr_game::audio::synth`)
takes 0.07 % in the yard. Both runs are capped at 60 FPS, so only a drop below the cap would show. No new hot spot.

## P4: the 0.5.2 hardening fixes (2026-12-13)

Plan v0.5.2, D8. Same method as P3b (capped at 60 FPS, `--offscreen`, 1900 frames under `perf`, FPS from the 600 and
1800 frame runs), with two more views: **mapview** (Mansion, map open while walking) and **loadview** (Mansion, a
quickload every 120 frames, which resets the key doors and the walk grid). Each binary ran 3 times, each run next to
a run of the v0.5.1 binary (`2021eda`); the tables give medians. Binaries are release builds with line tables.

### Baseline P4a and the checkpoints

Checkpoints are the commits at 20, 25, 30, 35 and 40 commits after `v0.5.1`, and the tip of the code (`4df7bf9`).

| Commit count | Commit | yard | mansion | warehouse | mapview | loadview |
|---|---|---|---|---|---|---|
| P4a | `2021eda` (v0.5.1, first 3 runs) | 59.35 | 59.52 | 59.29 | 59.38 | 59.23 |
| 20 | `6ad4249` | 59.44 | 59.64 | 59.64 | 59.46 | 59.38 |
| 25 | `db2d1b0` | 59.41 | 59.46 | 59.06 | 59.32 | 59.20 |
| 30 | `b218942` | 59.20 | 59.67 | 59.52 | 59.46 | 59.44 |
| 35 | `362a047` | 58.97 | 49.02 | 55.92 | 50.42 | 49.55 |
| 40 | `55279b7` | 55.50 | 48.92 | 56.15 | 50.23 | 49.96 |
| tip | `4df7bf9` | 58.91 | 48.72 | 55.53 | 51.26 | 49.61 |

From about 10:30 on, the machine ran slower: the v0.5.1 binary itself dropped to 49 FPS in the Mansion in the runs
next to checkpoints 35, 40 and the tip (one baseline run there read 23.9 FPS in the yard). The gate therefore compares
each binary with the v0.5.1 runs made beside it.

### The tip against v0.5.1, run side by side

| View | Own code | `guard_move` (v0.5.1) | map painting (v0.5.1) | FPS | v0.5.1 FPS | Change |
|---|---|---|---|---|---|---|
| yard | 1.80 % | 0 % (0 %) | 0.02 % (0.01 %) | 58.91 | 55.00 | 7.1 % |
| mansion | 3.40 % | 0.07 % (0.03 %) | 0.01 % (0.01 %) | 48.72 | 48.94 | −0.4 % |
| warehouse | 2.91 % | 0.05 % (0 %) | 0.02 % (0 %) | 55.53 | 56.13 | −1.1 % |
| mapview | 2.91 % | 0.04 % (0.01 %) | 0 % (0 %) | 51.26 | 47.08 | 8.9 % |
| loadview | 3.45 % | 0.04 % (0.02 %) | 0 % (0.01 %) | 49.61 | 49.88 | −0.5 % |

Every view is within 3 % of v0.5.1 or faster. The self share of `guard_move` grew from 0.01 to 0.03 % to 0.04 to
0.07 %: the wall check on the way back from a closing door, the check that a kept path is still walkable, and the
shared search budget. It is over the 1.2 times rule of D8, but at a few samples per run it is below the resolution
of the profile, and every frame stays at the cap. Accepted. `astar` never shows in a profile (the searches run in
`guard_move`). The map painting (`show_map`) stays at 0.00 to 0.02 %. The ten hottest own functions of the tip are
Bevy system parameters and queries over game types (the sound store, the HUD and map nodes, the torch flicker), each
at 0.13 % or less; none is new work of 0.5.2. Own code is the share of samples in functions of `rr_game` and
`rr_core`, including Bevy code built for their types, so it is higher than in P3b.

### Start-up

Wall time of a 30-frame run, 9 runs per binary, alternating, median:

| View | v0.5.1 | 20 | 25 | 30 | 35 |
|---|---|---|---|---|---|
| yard | 1.62 s | 1.64 s | 1.64 s | 1.63 s | 1.62 s |
| mansion | 1.87 s | 1.92 s | 1.87 s | 1.87 s | 1.86 s |
| warehouse | 1.64 s | 1.64 s | 1.64 s | 1.64 s | 1.66 s |

All within 3 % of v0.5.1. Checkpoints 40 and the tip change no start-up code against 35 (save text and tests).

## P5: before the v0.6.0 stream merges (2026-12-13)

Plan v0.6.0, D69. Due by the count: six counted commits (command 1 of plan v0.6.0 section 4c) since the P4 tip
`4df7bf9`, all docs or version.
The measured code is the code of `v0.5.2`; only documents changed. P5 is the baseline for the v0.6.0 batch.

| Item | Value |
|---|---|
| Measured commit | `b5f9ff4` on `rc/v0.6.0` (same code as `v0.5.2`) |
| Binary | release build with line tables, as P4; SHA-256 `826859fd045cb0b6ba1b6fd596e1374791c3763c609082c512052a0c8ab01bfa` |
| Machine | as P1 to P4; mains power; no other build ran. Review tasks without builds ran beside the `perf` runs and the timing runs |
| Frame rate | capped (60 FPS); FPS = 1200 / (t1800 − t600), three pairs per view, median |
| Input scripts | [`map.txt`](performance/scripts/map.txt) (SHA-256 `864e17eca727a65bd33870ae16faea3d95d8f5d91b37dc6d803aa19b7419cd78`) and [`load.txt`](performance/scripts/load.txt) (`8336ac7ee7f40b539401a4eabd1f47833acd983a451d54118ba1aa17d658c107`), the P4 files, unchanged |
| Profile | `perf record -e cycles:u -F 499 --call-graph dwarf --user-callchains`, 1900 frames per view; report `--no-children --time 30%-100% --sort dso,sym` |

Views: yard, mansion and warehouse as in P1; **kitchen** `--mission mansion --spawn 7.5,0,1.0,180,-15`; **mapview** and
**loadview** as in P4 (`--mission mansion --spawn 0.25,0,14.3,180 --script <file>`).

### Frame rate (capped)

| View | Median FPS | The three runs |
|---|---|---|
| yard | 59.64 | 59.52, 59.67, 59.64 |
| mansion | 59.70 | 59.64, 59.70, 59.70 |
| warehouse | 59.67 | 59.70, 59.49, 59.67 |
| kitchen | 59.52 | 59.52, 59.73, 59.41 |
| mapview | 59.64 | 59.61, 59.64, 59.67 |
| loadview | 59.64 | 59.64, 59.70, 59.61 |

Every view holds the cap. The WISH-047 floor (60 FPS on High, uncapped) cannot be read from capped runs; the first
uncapped run is P6. The mansion, map and load views read 48.72 to 51.26 FPS in P4; P4 says the machine ran slower
from about 10:30 that day, and the v0.5.1 binary dropped the same way beside it. P5 shows the same code at the cap, so
those P4 readings came from the machine, not from the code.

### Where the CPU time goes (steady state, top entries)

The ten hottest entries are the same kinds as in P4 in every view: libc code without symbols called from the driver
(10.2 to 11.3 %), the task pool queue (`ConcurrentQueue::pop`, 3.0 to 3.7 %), Bevy's executor (`tick_executor`, 2.2
to 2.9 %), frustum tests (`Frustum::intersects_obb`, 2.2 to 3.1 % in the mission views) and point-light visibility
(`check_point_light_mesh_visibility`, up to 1.0 %). No function of `rr_game` or `rr_core` is among the ten hottest. No
hot spot is new.

### Start-up

Wall time of a 30-frame run, nine runs per view, median: yard 1.19 s, mansion 1.42 s, warehouse 1.22 s (eight runs:
the crashed run below is left out). A 120-frame
yard run (t0 for plan v0.6.0 D70): 2.70 s, median of three. These are lower than the P4 table (1.62 to 1.87 s), which
was measured while the machine ran slower.

### A crash at 30 frames

One of the 27 runs of 30 frames (warehouse) ended with signal 11 (exit 139). This is defect BUG-003 (F-B3a): a run that
quits soon after the start can crash. Before, only runs of 1 and 5 frames were known to fail. Study S3 of plan v0.6.0
takes this case in. The crashed run was not repeated (the rule to repeat a crashed run came after P5, plan v0.6.0
D69).

## P5a: code unchanged since P5 (2026-12-13)

Plan v0.6.0 D69 and question Q38: six counted commits since P5 (plan revisions, decisions and the story; run records are not counted). `git diff -U0
b5f9ff4 1fe3542 -- crates Cargo.toml Cargo.lock rust-toolchain.toml` prints nothing, so the game code is the code P5
measured. No new measurement.

## P5b: code unchanged since P5 (2026-12-13)

Plan v0.6.0 D69 and question Q38: five counted commits since P5a (plan revisions and the WISH-046 note). Command 2 of
plan v0.6.0 section 4c with `LAST_MEASURED=b5f9ff4` on `3a61dbb` prints `equal`. No new measurement.

## P5c: code unchanged since P5 (2026-12-14)

Plan v0.6.0 D69 and question Q38: 5 counted commits since P5b (plan revisions and decision notes). Command 2 of plan
v0.6.0 section 4c with `LAST_MEASURED=b5f9ff4` on `b8d8a06` prints `equal`. No new measurement.

## P5d: code unchanged since P5 (2026-12-14)

Plan v0.6.0 D69 and question Q38: 4 counted commits since P5c (plan revisions; recorded one commit early). Command 2 of plan v0.6.0 section 4c
with `LAST_MEASURED=b5f9ff4` on `5b4038b` prints `equal`. No new measurement.

## P5e: code unchanged since P5 (2026-12-14)

Plan v0.6.0 D69 and question Q38: 5 counted commits since P5d (plan revisions and the swing study). Command 2 of plan
v0.6.0 section 4c with `LAST_MEASURED=b5f9ff4` on `ab03c92` prints `equal`. No new measurement.

## P5f: code unchanged since P5 (2026-12-14)

Plan v0.6.0 D69 and question Q38: 5 counted commits since P5e (plan revisions). Command 2 of plan v0.6.0 section 4c with
`LAST_MEASURED=b5f9ff4` on `87544a4` prints `equal`. No new measurement.

## Baselines for v0.6.0 (study S4, 2026-12-14)

Plan v0.6.0 D64 and study S4. The patches in `docs/performance/patches/` copy the `--uncapped` code of `6b74c54` into
the `v0.3.0` and `v0.5.2` trees: no wait between frames and the per-frame GPU wait (`add_gpu_wait`) in every run that
is not headless.

| Build | Binary SHA-256 | Size (bytes) |
| --- | --- | --- |
| `v0.3.0` patched (`d72c38c-dirty`) | `e83b66ac54e0cc3e2f246119f8aec8c1ec722a1dec290df122fdc226d90e28c2` | — |
| `v0.5.2` patched (`695feb5-dirty`) | `88c0350fabfe44d8725b74ce0dfc2e8129a20fcf81408cd57a1bdf2454ed49ae` | 119,287,880 |
| `v0.5.2` release, unpatched | `f6ebfef81d146ed4740bb5908f037ca3a5f4f1b017312c7633f859ad5bebc7c6` | 119,258,840 |

Cap-gone proof: yard view (`--spawn 0,0,-6,180,5`), `--offscreen`, one run each of `--frames 600` and `--frames 1800`,
FPS = 1200 / (t1800 − t600), sound to the silent sink (D74). The graphics row is the S1 copy `aa4493a`.

| Build | t600 (s) | t1800 (s) | FPS |
| --- | --- | --- | --- |
| `v0.3.0` patched | 18.87 | 58.08 | 30.6 |
| `v0.5.2` patched | 19.85 | 56.43 | 32.8 |
| `v0.5.2` unpatched (capped) | 11.08 | 33.27 | 54.1 |
| graphics `aa4493a` capped | 11.88 | 36.81 | 48.1 |
| graphics `aa4493a` `--uncapped` | 19.35 | 59.61 | 29.8 |

Reading: the cap is gone in every uncapped build (no figure sits at 60), but the uncapped figures are lower than the
capped ones. The per-frame GPU wait makes the CPU wait for the GPU in every frame, so the two no longer overlap. The
uncapped figure is therefore the throughput of one frame after the other, not the fastest the game can run. All
uncapped builds use the same code, so comparisons between them (B2, B3) stay like for like. The capped figures of today
(48 to 54 FPS) are below P5's 59.6 FPS on the same machine, so baseline and candidate are measured back to back in one
session (plan v0.6.0 section 7a). Follow-up for v0.7.0: a measuring mode that keeps the overlap.

## P6: before the 0.6.0 bump (2026-12-23)

Plan v0.6.0 "the harp", step 5 (WISH-046). The new build is the harp candidate; the old build is the P5 binary. Both ran
in turns on a busy machine, so only old against new counts.

| Item | Value |
|---|---|
| Measured commit | `3ed23ce` on `rc/harp`; `--version` prints "0.5.2 (3ed23ce, release)", because the number is raised in the release commit. After it, only `44644d4` changed game code: one notice line in `equipment.rs` (a braced guard struck from behind) |
| New binary | release build with debug info, as P5; SHA-256 `d98c5af0718dddf0b2b7ad2496875cf24f22d5310f3110138174d6d1ec09738e` |
| Old binary | the P5 binary (`b5f9ff4`, same code as `v0.5.2`), SHA-256 in P5 |
| Machine | as P1 to P5, but busy: test runs of another project ran the whole time (load average 15 to 60). GPU at 85 to 86 °C and 607 MHz while the game ran. NVIDIA driver 620.85.02 since 2026-12-18 (P5: 620.70.06) |
| Frame rate | capped (60 FPS), as P5. `--uncapped` comes with v0.7.0, so P6 is not the first uncapped run that P5 expected |
| Views, scripts | as P5 |
| Profile | new build only; `perf` as P5, 1200 frames per view including the loading; report options as P5 |

**How to read P6.** No reading reaches the cap (P5: 59.5 to 59.7 FPS in every view). The machine set the pace: one
build in one view ranged from 37.0 to 54.4 FPS within one series (yard, old build, series B). So no figure of P6 compares with the absolute numbers
of P5, and the WISH-047 floor and the 3 % rule of WISH-046 cannot be judged from P6. Only pairs of old and new, run
back to back, count.

### Frame rate: old against new, in turns

Series B: FPS = 900 / (t1200 − t300). Series C: FPS = 600 / (t900 − t300). Each row is one pair.

| Series | View | Old | New | New − old |
|---|---|---|---|---|
| B | kitchen | 32.0 | 35.1 | +3.1 |
| B | yard | 37.0 | 37.3 | +0.3 |
| B | kitchen | 33.3 | 35.6 | +2.3 |
| B | yard | 53.6 | 56.5 | +2.9 |
| B | kitchen | 34.1 | 36.2 | +2.1 |
| B | yard | 54.4 | 44.2 | −10.2 |
| C | yard | 25.5 | 34.4 | +8.9 |
| C | mansion | 32.9 | 31.0 | −1.9 |
| C | warehouse | 51.2 | 42.4 | −8.8 |
| C | yard | 34.5 | 29.4 | −5.1 |
| C | mansion | 34.4 | 29.2 | −5.2 |

Series C was stopped after one more old warehouse run (35.6 FPS, no partner). Medians per view and series: kitchen
(B) old 33.3, new 35.6; yard (B) old 53.6, new 44.2.

What the pairs show: 11 pairs, the new build ahead in 6 and behind in 5, differences from −10.2 to +8.9 FPS, median
+0.3 FPS. The spread of one build in one view (yard, old: 37.0 to 54.4 in series B alone) is far larger than that median. The pairs
show no difference between the builds. They do not rule one out either: with 11 pairs and this spread, a change of a
few FPS either way would go unseen. The kitchen pairs all favour the new build (+2.1 to +3.1), but three pairs are too
few to count.

Series A ran the new build alone, FPS = 1200 / (t1800 − t600) as in P5: yard 57.3 and 36.2, mansion 44.2 and 55.3,
warehouse 35.1 and 42.0, kitchen 33.7 and 34.8, mapview 35.0 and 45.8, loadview 37.1 (the second round was stopped).
Without the old build beside them, these figures are not compared.

### Start-up: old against new, in turns

Wall time of a 120-frame run, five pairs per view (series C):

| View | Old, median | New, median | New − old, per pair (s) |
|---|---|---|---|
| yard | 4.49 s | 4.89 s | −0.04, +0.74, +0.95, −0.08, +0.12 |
| mansion | 4.73 s | 5.09 s | +0.25, −0.51, −0.32, −0.29, +0.36 |
| warehouse | 4.30 s | 4.23 s | +0.25, −0.13, +0.12, +0.01, +0.17 |

The new build is slower in 9 of 15 pairs, and the runs of one build spread by up to 2.4 s (mansion, old: 4.19 to
6.63 s). No difference is shown. Whether the harp, which renders on its own thread at the start (study H-S1), costs a
busy machine time at the start stays open. The 30-frame times are not usable: 28 of the 30 runs crashed (below), and
the two clean runs (new build, mansion, 2.89 s and 2.63 s) have no old partner. None of these times compares with P5.

### Where the CPU time goes (new build, steady state)

The hottest entries are the kinds known since P1: `clock_gettime` (vDSO) 6.5 % (yard), 14.6 % (mansion), 12.6 %
(warehouse) and 9.2 % (kitchen); `pthread_rwlock_unlock` and `_wrlock` 5.9 to 11.6 %; libc code without symbols (largest
entry 5.7 to 9.7 %); Bevy's executor (`tick_executor`, 1.2 to 1.7 %) and task queue (`ConcurrentQueue::pop`, 1.1 to 1.6 %, not in the kitchen's list); frustum
tests (`Frustum::intersects_obb`, 1.0 to 1.7 % in the mission views); NVIDIA driver code (1.1 to 2.1 % in the mission
views). P1 to P3 put `clock_gettime` and the lock calls on the driver thread at 5.7 to 7.7 % and 7.0 to 9.4 %. In the
mansion and the warehouse `clock_gettime` now takes about twice that share. P6 cannot say why: there is no profile of
the old build under the same load, and the report names no callers. A driver thread that waits for a GPU held at
607 MHz, or the new driver, could explain it (not verified). It is not game code.

Game code (`rr_game` and `rr_core`) takes 2.21 % (yard), 2.40 % (mansion), 2.45 % (warehouse) and 2.11 % (kitchen).
No game function is among the twelve hottest entries of any view. The largest are `rr_core::light::Aabb::blocks_segment`
(the light ray test, 0.19 to 0.31 % in the mission views) and `rr_game::audio::synth::sing` (the mumbled voice of a
spoken line, 0.17 % in the yard). P1 measured 0.8 to 1.3 % for game code. P6 counts every symbol that names a game type,
which includes Bevy code built for game types, over a window that includes the loading, and it has no profile of the old
build; so the higher share is not explained. No new hot spot in game code.

The harp: no harp function (`synth::harp_tune`, `synth::harp_job_loop`, module `harp`) is among the game entries the
report lists. The harp renders once, at the start, on its own thread (H-S1). Its share is not measured.

### The crash at 30 frames (BUG-003)

28 of the 30 runs of 30 frames ended with signal 11 (exit 139): old build 15 of 15, new build 13 of 15 (P5: 1 of 27).
Later the same command gave the new build exit 0 and the old one exit 139. Every run of 120 frames or more whose exit
code was recorded (series A and C) ended with 0; series B did not record exit codes. A core dump of a crashed old run
shows one Bevy task-pool thread inside `create_compute_pipeline` in the NVIDIA driver library (`libnvidia-glcore`) and
another inside `create_render_pipeline`. This supports what study S3 of plan v0.7.0-look suspects: pipelines still
compile when the game quits. The busy machine probably makes the crash more frequent, because the pipelines take longer
to build (not verified). The defect is not new in 0.6.0: the 0.5.2 build crashed in every run. The fix stays planned
for v0.7.0 (`wip/quit`, D66).

Follow-up (plan v0.6.0 "the harp"): repeat P6 on a quiet machine, with old and new in turns and a profile of both
builds.

## P7: before the 0.7.0 bump (2026-12-24)

Plan v0.7.0-look, step 4 (WISH-046). The figures of the presets and the limits are in
[the graphics design, section 7](design/graphics.md#7-results); this record keeps the conditions, start-up and the CPU
profile.

| Item | Value |
|---|---|
| Measured commit | `b500344` on `rc/v0.7.0` with the version raised to 0.7.0; the bump changes only version lines |
| Binary | the 0.7.0 release build; its SHA-256 was not recorded |
| Machine | as P6, and busy again: other programs ran the whole time (load average 13 to 42). NVIDIA RTX A2000 8GB Laptop GPU, driver 620.85.02, GPU clock read once at 607 MHz (an idle reading). 2026-12-24, 03:45 to 05:25 Berlin |
| Frame rate | uncapped (`--uncapped`), 1600 × 900, `--offscreen`; the `render:` line of 600-frame runs, a shorter method than section 5 of the graphics design |
| Profile | `perf record -e cycles:u -F 499`, 500 frames per view; report `--time 30%-100%` |

### Frame rates

Medians at `high`: yard 26.4, warehouse 33.3, kitchen 18.0, mansion 21.9 FPS. Single runs spread by up to a factor
of two, so only columns and pairs taken at the same time compare (graphics design, section 7). The WISH-033, WISH-029
and WISH-038 limits are met by the median of their pairs. No view reaches the WISH-047 floor of 60 FPS at `high`;
that floor is the goal of a later release.

In the yard the scans cost 5.6 % of the frame rate and the five new sets 3.9 % more frame time (medians of the pairs),
more than the 3 % of WISH-046. The reason is written: they are the photo-scanned textures that WISH-029 and WISH-038
ask for, each within its own limit.

### Start-up

Wall time of a 120-frame run in the yard, the quit wait taken out, five pairs in turn: the 0.5.2 release build 5.70 s,
0.7.0 5.73 s (medians). The pairs differ by +0.10, −0.38, +0.03, +0.75 and −0.26 s, median +0.03 s. No difference is
shown, and the growth stays far below the 2 s that would go into the changelog. P7 is the first measured run after the
quit fix of 0.6.1 (BUG-003), which adds a wait to short runs, so its start-up figures begin a new series: they are not
compared with P6 or older runs.

### Where the CPU time goes (steady state)

The largest entries are the kinds known since P1: libc code without symbols (the largest entry, 10.4 to 11.3 %),
`clock_gettime` (vDSO, 2.1 to 3.4 %), `pthread_rwlock_unlock` and `_wrlock` (1.1 to 2.4 % each), Bevy's executor
(`tick_executor`, 1.5 to 1.8 %), `malloc` (1.1 to 1.5 %), frustum tests (`Frustum::intersects_obb`, 1.5 to 2.4 % in
the mission views) and `wgpu` queue submits (0.9 to 1.2 %). The warehouse lists the audio resampler of `rodio` (1.2 %),
the kitchen Bevy's transform propagation (1.6 %).

Game code (every symbol that names a game type, as P6 counts it) takes 2.96 % (yard), 3.47 % (mansion), 4.97 %
(warehouse) and 4.99 % (kitchen); P6 measured 2.11 to 2.45 %. P7 profiles runs of 500 frames, P6 runs of 1200 frames,
so the two windows differ and the rise is not explained. In the warehouse the largest of these entries are `rodio`
code that plays the game's own sounds.

The largest game function is `rr_core::light::Aabb::blocks_segment` (the light ray test): 1.0 % in the kitchen, 0.13 to
0.38 % in the other views (P6: 0.19 to 0.31 % in the mission views). No new hot spot: only in the kitchen is a game function among
the ten hottest entries, this ray test as the tenth. It is watched in the next run.

### Size

The release program is 134,035,168 bytes (0.5.2: 119,258,840). The texture folder holds 13,556,912 bytes; the scans
are built into the program.

Follow-up: repeat P7 on a quiet machine by the full method of the graphics design, section 5.

## P8: before the 0.8.0 bump (2026-12-25)

WISH-046, plan v0.8.0. The runs that were due after every five commits since P7 were not made; P8 covers all of them.

| Item | Value |
|---|---|
| Measured commit | `b83a62d` on `rc/v0.8.0`, release build, SHA-256 `a3d6f9d8…4f09`, against the published 0.7.0 Linux program, SHA-256 `7150aefa…2eb1` |
| Machine | as P7, busy: load average 13 to 103 in the first series, 7.5 to 13 in the second. 2026-12-25, 04:44 to 05:13 Berlin |
| Method | as P7: `--quality high --uncapped --offscreen`, 600 frames, old and new in turn; median of each build |

### Frame rates against 0.7.0

| View | 0.7.0 | 0.8.0 | Pairs |
|---|---|---|---|
| yard, first series | 25.0 | 20.6 | 5, ratios 76 to 115 % |
| yard, second series, calmer | 30.0 | 31.4 | 10, ratios 93 to 115 % |
| warehouse | 20.0 | 21.1 | 5, ratios 79 to 130 % |
| kitchen | 22.0 | 20.6 | 5, ratios 86 to 106 %, median 102.7 % |
| mansion (reference only) | 22.6 | 25.5 | 5, ratios 96 to 113 % |

No slowdown is shown. The first yard series looked slower, so ten more pairs were run, with the order changed in every
second pair; the new build was faster in seven of them. The spread is still too wide to prove the 3 % rule. The quiet run (question Q48)
stays open: the machine was never quiet, and 60 FPS at `high` stays the goal of a later release.

### Start-up and size

A 120-frame run in the yard with the quit wait: 0.7.0 3.72 s, 0.8.0 4.05 s (medians of five pairs; differences +0.48,
−0.20, −0.02, +0.68 and −0.34 s, median −0.02 s). No difference is shown. The program is 133,942,008 bytes (0.7.0:
134,024,616).

### Where the CPU time goes

The hot entries are those of P7. Game code takes 2.6 % (yard), 3.4 % (warehouse), 4.6 % (kitchen) and 5.2 % (mansion).
Its largest entry is again the light ray test `Aabb::blocks_segment` with 0.07 to 0.51 %. The path smoothing of
the walk grids (`NavGrid::smooth`) takes 0.35 % in the mansion.

The warehouse now has three walk grids. In a whole headless autoplay of that mission, which opens doors, building the
grids is not among the twelve largest game entries (0.28 % and more); `NavGrid::smooth` takes 0.45 % and
`guard_move` 0.35 %. The time of one rebuild was not measured alone.

## P9: before the 0.9.0 bump (2026-12-26)

WISH-046, plan v0.9.0. P9 covers the hits, the hands, the rust, the old walls and the doors in one run; the runs that
were due after every five commits (P9 to P11 of the plan) were not made one by one.

| Item | Value |
|---|---|
| Measured commit | `cb86670` on `rc/v0.9.0`, release build, SHA-256 `877bc017…6d18`, against a release build of tag `v0.8.1` on the same machine, SHA-256 `667c2df4…f1a3`. The first table measures the older `12b9811`, which has the walls and the hits but not yet the hands and the doors |
| Machine | as P7, very busy: load average 22 to 42 on 20 threads, 2026-12-26, 01:55 to 03:37 Berlin |
| Method | as P8, `--quality high --uncapped --offscreen`, but 300 frames (240 after the warm-up); old and new in turn; median of each build |

### Frame rates against 0.8.1

| View | 0.8.1 | `12b9811` | Pairs |
|---|---|---|---|
| yard | 18.2 | 20.4 | 3, ratios 88 to 112 % |
| mansion, front | 18.6 | 15.3 | 3, ratios 81 to 120 % |
| mansion, hall | 13.9 | 12.3 | 3, ratios 88 to 102 % |
| warehouse | 12.9 | 14.1 | 3, ratios 103 to 109 % |

The front of the mansion has the most new stains (225 draw calls), so it was measured again with `cb86670`, ten pairs,
the order changed in every second pair: 0.8.1 18.2, new 18.0; ratios 77 to 130 %, median 98 %. No slowdown is shown,
but the spread is too wide to prove the 3 % rule. The quiet run (questions Q48 and Q69) stays open: the machine was
never quiet.

### Start-up and size

A 120-frame run in the yard with the quit wait, five pairs: 0.8.1 6.98 s, new 7.23 s (medians; differences −0.23,
+1.28, +1.24, −2.12 and +0.29 s, median +0.29 s). The spread is larger than the difference. The program is
134,854,696 bytes (0.8.1: 133,942,048).

### Where the CPU time goes

`perf record -e cycles:u -F 499`, 500 frames per view, report `--time 30%-100%`, `cb86670` only. The kitchen view of
P8 was not profiled again.

Game code takes 1.8 % (yard), 2.9 % (mansion, front) and 3.2 % (warehouse); P8 measured 2.6, 5.2 and 3.4 %. The largest
entries are the kinds known since P1: libc code without symbols, `clock_gettime` (4 to 12 %), the locks of
`pthread_rwlock` (4 to 11 % together) and Bevy's executor. The largest game function is the light ray test
`Aabb::blocks_segment` in the mansion (0.19 %) and the singing voice `audio::synth::sing` in the warehouse (0.21 %).
Nothing of the new hits, hands or walls is among the five largest game entries, except `pose_viewmodels` in the
warehouse (0.09 %). No new hot spot.

## P10: before the 0.10.0 bump (2026-12-28)

WISH-046, plan v0.10.0. P10 covers the wounds, the drawn bow, the arrows that stay and the maintenance cycle in one run on
the merged tree. The plan asked for two runs, P10 after B2 and P11 after M1; they were not made one by one.

| Item | Value |
|---|---|
| Measured commit | `b649dce` on `rc/v0.10.0`, release build, SHA-256 `09c6f613…6708`, against a release build of tag `v0.9.1` on the same machine, SHA-256 `724741b3…ae0e`. The three crate patches of `058c194` came after it |
| Machine | as P7, very busy: load average 48 to 127 on 20 threads, 2026-12-28, 01:13 to 01:40 Berlin |
| Method | as P9, `--quality high --uncapped --offscreen`, 300 frames (240 after the warm-up); three pairs per view, the order changed in every second pair; median of each build |

### Frame rates against 0.9.1

| View | 0.9.1 | `b649dce` | Ratios of the pairs |
|---|---|---|---|
| yard | 10.0 | 9.9 | 99 to 106 % |
| mansion, front | 9.8 | 10.0 | 102 to 103 % |
| mansion, hall | 9.5 | 10.5 | 102 to 121 % |
| warehouse | 11.9 | 11.5 | 95 to 112 % |

No slowdown is shown, but three pairs on a machine this busy cannot prove the 3 % rule. No view held many shot arrows; the
cost of 60 of them was not measured. The quiet run (questions Q48 and Q69) stays open.

### Start-up and size

A 120-frame run in the yard with the quit wait, five pairs: 0.9.1 8.23 s, new 9.89 s (medians; differences +1.94, −0.25,
+5.68, +1.22 and +3.96 s). That looked like a slower start, so eight more pairs were timed with the CPU time next to the
wall time: 0.9.1 13.2 s of CPU time and 13.6 s of wall time, new 13.0 s and 11.9 s. Five pairs without rendering
(`--headless`): 2.59 s of CPU time against 2.55 s. So the first difference came from the load, not from the build. The
program is 135,441,624 bytes (0.9.1: 134,960,824).

### Where the CPU time goes

`perf record -e cycles:u -F 499`, 500 frames per view, report `--time 30%-100%`. The largest entries are the kinds known
since P1. Every symbol that names a game type, counted down to 0.01 %, takes 6.3 % (yard), 7.1 % (mansion, front), 8.5 %
(hall) and 7.0 % (warehouse). P9 gives 1.8 to 3.2 %, but counted another way: the 0.9.1 build, profiled in the hall like
this, takes 8.6 %. The largest game function is the light ray test `Aabb::blocks_segment` (0.29 to 0.66 %), next to the
singing voice `audio::synth::sing` (up to 0.50 %). The arrow systems take 0.05 % or less each. No new hot spot.

## P11: before the 0.11.0 bump (2026-12-29)

WISH-046, plan v0.11.0. By the owner's rule of 2026-12-28 this is the one run of the release. It takes the place of the runs
the plan calls P12 and P13, and the next run is P12. It covers the guards' fight, the block and the drawn weapons.

| Item | Value |
|---|---|
| Measured commit | `6acf2c5` on `rc/v0.11.0`, release build, SHA-256 `698b34ee…8eec`, against a release build of tag `v0.10.0` on the same machine, SHA-256 `111824e0…6d89`. After that commit only tests, texts and the version changed |
| Machine | as P7, nearly quiet: load average 1.8 to 7.2 on 20 threads, 2026-12-29, 09:53 to 10:09 Berlin; no build ran |
| Method | as P10, `--quality high --uncapped --offscreen`, 300 frames (240 after the warm-up), the order changed in every second pair; median of each build |

### Frame rates against 0.10.0

| View | Pairs | 0.10.0 | `6acf2c5` | Ratios of the pairs |
|---|---|---|---|---|
| yard | 12 | 33.0 | 33.9 | 94 to 107 %, median 101 % |
| mansion, front | 4 | 26.6 | 27.7 | 100 to 107 %, median 101 % |
| mansion, hall | 3 | 22.8 | 23.8 | 94 to 113 %, median 97 % |
| warehouse | 11 | 27.0 | 27.0 | 95 to 110 %, median 101 % |

Left out: the last hall pair (9.3 against 23.8) and the last warehouse pair of the first round (14.9 against 9.7), because
the rate of one build fell to less than half there while the load rose; the cause was not looked for. The first three warehouse pairs were 2 to 5 % slower, so eight more
pairs were run for the warehouse and the yard; they show no slowdown. The rates are three times those of P10, because the
computer was nearly quiet. They stay far below the 60 FPS of WISH-047 on `high`, and the run of question Q48 (load below
1.0, every level) is still open.

### Start-up and size

A 120-frame run in the yard with the quit wait, five pairs: 4.03 s against 4.02 s (medians). The program is 135,856,680 bytes
(0.10.0: 135,442,912).

### What the fight costs

`perf record` as in P10. Every symbol that names a game type, counted down to 0.01 %, takes 4.8 % (yard), 5.5 % (mansion,
front), 5.4 % (hall) and 4.2 % (warehouse). The largest is still the light ray test `Aabb::blocks_segment` (0.16 to
0.53 %); `vitals::block::meet_blows` takes 0.06 % and `guards::guard_move` 0.06 %. No new hot spot. These views hold no fight,
so the three queries of a fight were timed alone, on the levels as loaded and in the slower development build, for every
guard's post against players in a grid of 13 by 13 places up to 9 m away:

| Query | When | Median | 99 % | Longest |
|---|---|---|---|---|
| Floor query (`cut_off`) | Each step, for each armed guard who hunts | below 1 µs | 2 µs | 4 µs |
| Places round the player for three guards (`fight_places`) | Each step of a fight of two or more | 1 µs | 91 µs | 104 µs |
| Hiding place (`hiding_place`) | Once, when a guard begins to keep away | 2 to 458 µs | 4.6 ms | 5.2 ms |

The longest search for a hiding place is under a third of a frame at 60 FPS and happens once per retreat, so it stays as it is.
