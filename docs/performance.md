<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Performance records

This page keeps one section per profiling run (WISH-046). A run follows each stream merge into the release branch,
and at the latest every five commits (rule in `AGENTS.md`, plan decision D60 in `plans/v0.5.0.md`).

How to read a section:

- **Self share:** the part of all CPU samples that fell inside the function itself.
- **Steady state:** the last 70 % of the run, after loading and the first frames.
- **Capped:** the game waits for the 60 FPS frame limit. Frame times from a capped run show the limit, not the
  speed of the game. They are never compared with an uncapped run.

## P1: after the foliage merge (2026-12-12)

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
