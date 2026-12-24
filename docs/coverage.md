# Coverage and mutation policy

This page states what the coverage and mutation gates measure and what they leave out.

## Gates

| Gate | Minimum | Measured by | Stage |
|---|---|---|---|
| Line coverage | 99% | cargo-llvm-cov | `./localPipeline.sh coverage` |
| Branch coverage | 99% | cargo-llvm-cov `--branch` | `./localPipeline.sh coverage` |
| Mutation score | 80% (informational) | cargo-mutants | `./localPipeline.sh mutants` (on request, not a default stage) |

Branch floor: the merged gameplay slice measured 92.41% branches (99.45% lines) on 2026-12-10. With the end-to-end work (WISH-017) it measured 92.52% branches (2263 of 2446) and 99.70% lines on 2026-12-11. With the cats and dogs (WISH-006 to WISH-008) it measured 93.03% branches (2454 of 2638) and 99.72% lines (31896 of 31986) on 2026-12-11; the new `animals` module and the animal sound recipes are at 100% of lines and branches. The 0.5.2 hardening fixes measured 94.31% branches (2950 of 3128) and 99.76% lines (38076 of 38167) at `4df7bf9` on 2026-12-13, so the floor was raised to 94%. The coverage step of WISH-079 (`wip/cov`, on top of `4def421`) measured 99.58% of production branches (2868 of 2880) and 99.98% of production lines (27649 of 27654) on 2026-12-23, so the floor was raised to 99%.
The gate is a ratchet: it fails below 99%, the target it reached on 2026-12-23, and it is never lowered.
Mutation testing is postponed (owner decision 2026-12-11): CI runs it only when started by hand, and the README has no mutation badge until it runs regularly. When it runs, it reports a score but does not fail CI (owner decision 2026-12-10, see
[owner wishes](decisions/0002-owner-wishes.md)).

Ratios are compared without rounding by `scripts/quality_gate.py`.
Mutation score = caught / (caught + missed + timeout). Timeouts count against the score.
Unviable mutants (they do not compile) are left out of both numbers.

## Scope

All production code in `crates/rr_core/src` and `crates/rr_game/src` is measured, apart from the files under Exclusions.
The build script `crates/rr_game/build.rs` is not measured either: cargo-llvm-cov leaves build scripts out unless
`--include-build-script` is given. Test code is not measured:

- cargo-llvm-cov leaves out `tests/` folders and files named `tests.rs` or `*_tests.rs`.
- `scripts/quality_gate.py` drops the lines of every item marked `#[cfg(test)]` in `crates/*/src`, and files that are compiled only for tests (`crates/rr_game/src/testing.rs`).

The gate and the badges use these production figures. The stage also prints the totals with inline test code, which the gate used up to 0.5.2.
It writes the uncovered production lines and branches of each file to `target/reports/uncovered.txt`.

Measured on 2026-12-23 at `8d5bc9b`, the commit of the scope change:

| Scope | Lines | Branches |
|---|---|---|
| Totals of cargo-llvm-cov, the gate up to 0.5.2 | 99.76% (38076 of 38167) | 94.31% (2950 of 3128) |
| Production code from the lcov report, the gate from 0.6.0 on (at `8d5bc9b`) | 99.72% (27021 of 27096) | 97.08% (2730 of 2812) |

The scope change left the floors at 99% lines and 94% branches. The coverage step of WISH-079 later raised the branch floor to 99%.

## Exclusions

| File | Why it is excluded | How it is still checked |
|---|---|---|
| `crates/rr_game/src/main.rs` | Entry point: it parses the command line, prints the version line, calls `startup_save_root` with the real environment (`std::env::var_os`) and the build's system, prints the note about the save folder to stderr and runs the app. It holds no rule and no branch of its own beyond the early exits; the save folder rule (WISH-081) lives in `savegame.rs` and is unit-tested with the environment passed in. | The E2E stage runs the built binary, E2E-025 without `--save-dir`. |
| `crates/rr_game/src/bootstrap.rs` | Opens the window, creates the GPU renderer and saves screenshots and recorded frames. These need a real display and GPU, which unit tests do not have. The decisions it acts on (`capture_action`, `record_path`, and for the exit wait of BUG-003 `quit_wait_step`, `quit_wait_line`, `merge_exit` and `picture_pending`; the cap `QUIT_WAIT_CAP` is one constant for every run; for `--uncapped` and the `render:` line `frame_pacing`, `held_frame_wait` and `fps_report`) and the creation of the `--record` folder (`prepare_record_dir`, called from `main.rs`) live in `cli.rs` and are unit-tested. | The E2E stage runs it headless in every journey, and where a display or `xvfb-run` is available also renders screenshots, a short `--record` run whose frames are checked and short runs that must quit cleanly (`scripts/e2e_render.sh`). Its unit tests run the headless app with a reading of the render world set by hand. |

Add an exclusion only with a row in this table.
