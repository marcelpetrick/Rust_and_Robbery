# Dependencies and tools

This page records every direct dependency and pinned tool, why it is used, and any held-back update.
Versions were checked against their registries on 2026-12-10.
On 2026-12-12 they were checked again: Python tools on PyPI, npm tools on the npm registry, and the GitHub Actions,
Rust, Node.js and the Rust crates and cargo tools by their latest GitHub release. The crates.io check of 2026-12-12 is
not done yet, so the crate versions still rest on the crates.io check of 2026-12-10.

## Rust crates

| Crate | Version | License | Why |
|---|---|---|---|
| bevy | 0.20.1 | MIT OR Apache-2.0 | Game engine: windowing, rendering, input, audio, ECS. Vision TEC-001. |
| winit | 0.30.13 | Apache-2.0 | Window system under Bevy. Named directly only to pick its Wayland features without the title-bar font stack (WISH-031, DEF-001). |
| serde | 1.0.230 | MIT OR Apache-2.0 | Serialization of save games. |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | JSON save format. |

Test-only crates (`[dev-dependencies]`, never part of the shipped game):

| Crate | Version | License | Why |
|---|---|---|---|
| rodio | 0.22.2 | MIT OR Apache-2.0 | Real audio sinks without a sound device for the sound-timer tests of `rr_game` (D16 of plan v0.5.2). Bevy's audio already builds this exact version; `default-features = false`, no feature added. |

`Cargo.toml` names the exact version of each crate, and a unit test checks that it matches `Cargo.lock` and this page.
`Cargo.lock` is committed. Every build uses `--locked`, so the exact resolved versions of all crates are pinned.

## Toolchain and tools

| Tool | Version | Used by stage | Notes |
|---|---|---|---|
| Rust stable | 1.100.1 | all | Pinned in `rust-toolchain.toml`. |
| `RUSTC_BOOTSTRAP=1` | — | coverage | Exception: branch coverage (`--branch`) is unstable. The coverage stage alone unlocks it on the pinned stable compiler instead of installing a nightly toolchain (saves about 1.6 GB). Shipped binaries never use it. Review when branch coverage stabilizes. |
| cargo-llvm-cov | 0.9.4 | coverage | Line and branch coverage. |
| cargo-mutants | 27.1.0 | mutants | Mutation testing. |
| cargo-audit | 0.23.0 | audit | RustSec advisories. |
| cargo-deny | 0.22.3 | deny | License, source and advisory policy (`deny.toml`). |
| cargo-cyclonedx | 0.5.10 | release | CycloneDX SBOM. |
| `scripts/release_notes.py` | in repo | release | Changelog from Conventional Commits. Replaces git-cliff, whose git library cannot read this SHA-256 repository. |
| actionlint | 1.7.12 | actions | Workflow lint. |
| yamllint | 1.38.0 | yaml | YAML lint (run through `uvx`). |
| Ruff | 0.17.7 | python | Python lint of `scripts/*.py` (run through `uvx`). Latest stable on PyPI on 2026-12-11. |
| Black | 26.12.0 | python | Python format check of `scripts/*.py` (run through `uvx`). Latest stable on PyPI on 2026-12-11. |
| markdownlint-cli2 | 0.24.2 | markdown | Markdown lint (run through `npx`). |
| uv | 0.13.15 in CI | python, yaml | Runs Ruff, Black and yamllint (`uvx`). CI pins it in `setup-uv`; locally it is a prerequisite. |
| Node.js | 26.15.0 (LTS) in CI | markdown, mermaid | Runs markdownlint-cli2 and mermaid-cli (`npx`). CI pins it in `setup-node`; locally it is a prerequisite. |
| mermaid-cli | 12.2.0 | mermaid | Renders every diagram. |
| shellcheck | system package | shell | Shell lint. |
| perf | system package (7.3.4) | none (profiling runs by hand, `docs/performance.md`) | Linux profiler (GPL-2.0), a tool only: never linked or shipped. Records use `perf report --stdio`. |

## Deferred updates

See [maintenance deferrals](maintenance-deferrals.md):

- DEF-002, open: `rodio` stays at 0.22.2 (latest stable 0.23.0), because Bevy 0.20.1 builds 0.22.2 and the sink tests
  need Bevy's own `rodio` types. It moves with the next Bevy release.
- DEF-001, closed on 2026-12-12: the `ttf-parser` advisory. The window title-bar font stack is no longer built.
