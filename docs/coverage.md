# Coverage and mutation policy

This page states what the coverage and mutation gates measure and what they leave out.

## Gates

| Gate | Minimum | Measured by | Stage |
|---|---|---|---|
| Line coverage | 99% | cargo-llvm-cov | `./localPipeline.sh coverage` |
| Branch coverage | 92% now, target 99% | cargo-llvm-cov `--branch` | `./localPipeline.sh coverage` |
| Mutation score | 80% (informational) | cargo-mutants | `./localPipeline.sh mutants` |

Branch floor: the merged gameplay slice measured 92.41% branches (99.45% lines) on 2026-12-10.
The gate is a ratchet: it fails below 92% and is raised with every slice until it reaches 99%.
Mutation testing reports a score but does not fail CI for now (owner decision 2026-12-10, see
[owner wishes](decisions/0002-owner-wishes.md)).

Ratios are compared without rounding by `scripts/quality_gate.py`.
Mutation score = caught / (caught + missed + timeout). Timeouts count against the score.
Unviable mutants (they do not compile) are left out of both numbers.

## Scope

All production code in `crates/rr_core` and `crates/rr_game` is measured. Tests are not.

## Exclusions

| File | Why it is excluded | How it is still checked |
|---|---|---|
| `crates/rr_game/src/main.rs` | Two-line entry point that only calls the app builder and exits with its code. | The E2E stage runs the built binary. |
| `crates/rr_game/src/bootstrap.rs` | Opens the window, creates the GPU renderer and saves screenshots. These need a real display and GPU, which unit tests do not have. | The E2E stage runs it headless on every run, and in CI (or with `RR_E2E_RENDER=1`) also on a virtual display with a screenshot. |

Add an exclusion only with a row in this table.
