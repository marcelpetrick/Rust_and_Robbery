# Dependencies and tools

This page records every direct dependency and pinned tool, why it is used, and any held-back update.
Versions were checked against their registries on 2026-12-10.
On 2026-12-12 they were checked again: Python tools on PyPI, npm tools on the npm registry, and the GitHub Actions,
Rust, Node.js and the Rust crates and cargo tools by their latest GitHub release.
On 2026-12-22 every direct crate, cargo tool, Python tool, npm tool, GitHub Action, uv, Node.js and Rust itself was checked
against its own registry. Every direct crate except `rodio` (DEF-002) was at its latest stable release already; Ruff,
markdownlint-cli2, uv, Node.js and compatible transitive crates in `Cargo.lock` were updated.
On 2026-12-24 `Cargo.lock` took the newer transitive crates `thiserror` 2.0.24, `zune-core` 0.5.6 and `zune-jpeg` 0.5.19.
Later that day every direct crate, cargo tool, Python tool, npm tool, GitHub Action, actionlint, shellcheck, uv,
Node.js and Rust itself was checked again. Rust 1.101.0 had just come out and was taken. The rest stayed, with the
open deferrals below. `cargo update` and the Node.js and Python locks had no newer compatible version.
On 2026-12-25 all of them were checked again, each against its own registry: every direct version is the latest stable
release except the open deferrals below. `Cargo.lock` took the newer transitive crates `cc` 1.16.0, `inventory` 0.3.29,
`pxfm` 0.2.4 and the `wasm-bindgen` family (0.2.131). The Node.js and Python locks had nothing newer.
On 2026-12-27 all of them were checked again: Python tools on PyPI, npm tools on the npm registry, and the direct
crates, cargo tools, GitHub Actions, actionlint, uv, Node.js and Rust by their release tags on GitHub. Every direct
version is the latest stable release except the open deferrals below. The lock of the SBOM validators took `webcolors`
26.12.0 (BSD-3-Clause), which `jsonschema` brings in. The Node.js and the other Python lock had nothing newer. The
GitHub Actions are now pinned by commit SHA. The direct crates and the cargo tools were looked up on crates.io the same
day, and `cargo update` took the newer transitive crate `proc-macro2` 1.0.112. Looked up again on 2026-12-28: `proc-macro2` 1.0.113,
`syn` 3.0.11 and `tokio` 1.55.1 are taken; `flate2` 1.2.0 waits (DEF-005).

## Rust crates

| Crate | Version | License | Why |
|---|---|---|---|
| bevy | 0.20.1 | MIT OR Apache-2.0 | Game engine: windowing, rendering, input, audio, ECS. Vision TEC-001. Feature `jpeg` (WISH-029) decodes the embedded photo-scanned textures; it pulls in `zune-jpeg` and `zune-core` (MIT OR Apache-2.0 OR Zlib). JPEG keeps the repository smaller than PNG. |
| winit | 0.30.13 | Apache-2.0 | Window system under Bevy. Named directly only to pick its Wayland features without the title-bar font stack (WISH-031, DEF-001). |
| serde | 1.0.230 | MIT OR Apache-2.0 | Serialization of save games. |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | JSON save format. |

Test-only crates (`[dev-dependencies]`, never part of the shipped game):

| Crate | Version | License | Why |
|---|---|---|---|
| rodio | 0.22.2 | MIT OR Apache-2.0 | Real audio sinks without a sound device for the sound-timer tests of `rr_game` (D16 of plan v0.5.2). Bevy's audio already builds this exact version; `default-features = false`, no feature added. |

Crates that a Bevy feature brings in (not named in `Cargo.toml`, pinned by `Cargo.lock`):

| Crate | Version | License | Why |
|---|---|---|---|
| zune-jpeg | 0.5.19 | MIT OR Apache-2.0 OR Zlib | JPEG decoder behind the Bevy feature `jpeg` (WISH-029): decodes the embedded photo-scanned textures. Allowed by `deny.toml`. |
| zune-core | 0.5.6 | MIT OR Apache-2.0 OR Zlib | Shared types of `zune-jpeg`, brought in with it. Allowed by `deny.toml`. |

`Cargo.toml` names the exact version of each crate, and a unit test checks that each crate of the first table matches `Cargo.lock` and this page.
A second unit test checks that each row of the table of crates a Bevy feature brings in gives the version `Cargo.lock` pins.
`Cargo.lock` is committed. Every build and test stage uses `--locked` (the on-request `mutants` stage does not), so the exact resolved versions of
all crates are pinned.

## Toolchain and tools

| Tool | Version | Used by stage | Notes |
|---|---|---|---|
| Rust stable | 1.101.0 | all | Pinned in `rust-toolchain.toml`. |
| `RUSTC_BOOTSTRAP=1` | — | coverage | Exception: branch coverage (`--branch`) is unstable. The coverage stage alone unlocks it on the pinned stable compiler instead of installing a nightly toolchain (saves about 1.6 GB). Shipped binaries never use it. Review when branch coverage stabilizes. |
| cargo-llvm-cov | 0.9.4 | coverage | Line and branch coverage. |
| cargo-mutants | 27.1.0 | mutants | Mutation testing. |
| cargo-audit | 0.23.0 | audit | RustSec advisories. |
| cargo-deny | 0.22.3 | deny | License, source and advisory policy (`deny.toml`). |
| cargo-cyclonedx | 0.5.10 | release | Lists the crates of the CycloneDX SBOM of each target. |
| `scripts/sbom.py` | in repo | release | Adds the fonts and scanned textures to the CycloneDX SBOM, derives the SPDX 2.3 SBOM from it and checks that both name the same parts. Uses only the Python standard library. |
| cyclonedx-python-lib | 11.14.0 | release | Apache-2.0. Checks each CycloneDX SBOM against the strict CycloneDX 1.5 JSON schema (extra `json-validation`); Locked in `tools/sbom/`. Latest stable on PyPI on 2026-12-27. |
| license-expression | 30.4.4 | release | Apache-2.0. Checks each licence of the CycloneDX SBOM against the SPDX licence list (`scripts/sbom_validate.py`; spdx-tools uses it too). Locked in `tools/sbom/`. Latest stable on PyPI on 2026-12-27. |
| spdx-tools | 0.8.5 | release | Apache-2.0. The SPDX project's Python tools: parses and validates each SPDX 2.3 SBOM. Locked in `tools/sbom/`. Latest stable on PyPI on 2026-12-27. |
| `scripts/release_notes.py` | in repo | release | Changelog from Conventional Commits. Replaces git-cliff, whose git library cannot read this SHA-256 repository. |
| actionlint | 1.7.12 | actions | Workflow lint. The download must match the SHA-256 in `localPipeline.sh`, taken from the checksums file of the same release. |
| `scripts/third_party_licenses.py` | in repo | release | Writes the licence notices of every linked crate for one target. Uses only the Python standard library and `cargo metadata`. |
| yamllint | 1.38.0 | yaml | YAML lint. Locked in `tools/python/`. |
| Ruff | 0.17.8 | python | Python lint of `scripts/`. Locked in `tools/python/`. Latest stable on PyPI on 2026-12-22. |
| Black | 26.12.0 | python | Python format check of `scripts/`. Locked in `tools/python/`. Latest stable on PyPI on 2026-12-22. |
| markdownlint-cli2 | 0.25.0 | markdown | Markdown lint. Locked in `tools/node/`. |
| uv | 0.14.0 in CI | python, yaml, release | Installs Ruff, Black and yamllint, and the SBOM validators, from the hashed locks. CI pins it in `setup-uv`; locally it is a prerequisite. |
| Node.js | 26.15.1 (LTS) in CI | markdown, mermaid | Runs markdownlint-cli2 and mermaid-cli; its `npm ci` installs them from the lock. CI pins it in `setup-node`; locally it is a prerequisite. |
| mermaid-cli | 12.2.0 | mermaid | Renders every diagram. Locked in `tools/node/`. |
| puppeteer | 25.19.0 | mermaid | Apache-2.0. The browser driver that mermaid-cli needs as a peer package. It downloads the browser build that belongs to this version. Locked in `tools/node/`. |
| shellcheck | system package | shell | Shell lint. |
| Python | 3.11 or newer, system package | e2e, coverage, python, markdown, release | Runs the scripts in `scripts/` and their tests; `tomllib` needs 3.11. CI uses the Python of the runner. |
| curl | system package | actions | Downloads actionlint. |
| perf | system package (7.3.4) | none (profiling runs by hand, `docs/performance.md`) | Linux profiler (GPL-2.0), a tool only: never linked or shipped. Records use `perf report --stdio`. |

GitHub Actions are pinned by the commit SHA of their release in `.github/workflows/`, with the release tag in a comment
(`uses: actions/checkout@<sha>  # v7.0.1`). A tag can be moved, a commit cannot. A test in
`scripts/tests/test_pipeline_config.py` checks every `uses:` line. To update an action, take the SHA of the new tag
(`git ls-remote --tags https://github.com/<owner>/<action>`; for an annotated tag, the line that ends in `^{}`).
Dependabot may not raise alerts for actions pinned by SHA (not verified), so each maintenance cycle also compares every
pinned action with its newest release and reads the release notes for security fixes.

## Lock files

`Cargo.lock` pins the crates. The Node.js and Python tools have their own lock files, so the same commit always gets the same tools:

| Folder | You edit | Lock file | Installed by the `tools` stage into |
|---|---|---|---|
| `tools/node/` | `package.json` | `package-lock.json` | `target/tools/node`, with `npm ci --ignore-scripts` |
| `tools/python/` | `requirements.in` | `requirements.txt` | `target/tools/python`, with `uv pip sync --require-hashes` |
| `tools/sbom/` | `requirements.in` | `requirements.txt` | `target/tools/sbom`, with `uv pip sync --require-hashes`; `scripts/release_assets.sh` installs the same folder when it is missing or old |

`package.json` has one entry under `overrides`: `katex` 0.18.10 for `micromark-extension-math`, which asks for 0.16. Versions up to 0.18.1 have the advisory GHSA-238p-pmpm-9mq7. A test checks the lock file. Remove the entry when `micromark-extension-math` asks for a fixed version.

Install scripts of npm packages stay off. The `tools` stage starts one of them by name: the browser download of `puppeteer`. The browser goes into `target/tools/puppeteer`.

Update a tool:

1. Change its exact version in `package.json` or `requirements.in`, and in the table above.
2. Renew the Node.js lock: `npm install --prefix tools/node --package-lock-only --ignore-scripts`.
3. Renew the Python lock: `uv pip compile tools/python/requirements.in --generate-hashes --upgrade --custom-compile-command "see docs/dependencies.md" --output-file tools/python/requirements.txt`.
   Renew the lock of the SBOM validators for every Python from 3.12 (the CI runners) up:
   `uv pip compile tools/sbom/requirements.in --universal --python-version 3.12 --generate-hashes --upgrade --custom-compile-command "see docs/dependencies.md" --output-file tools/sbom/requirements.txt`.
4. Run `./localPipeline.sh tools python yaml markdown mermaid`. Done when the last line is `PIPELINE PASSED`.
   After a change in `tools/sbom/`, also make the release assets once with two empty stand-in archives:

   ```sh
   mkdir -p dist
   touch dist/rust_and_robbery-v0.0.0-x86_64-unknown-linux-gnu.tar.gz dist/rust_and_robbery-v0.0.0-x86_64-pc-windows-msvc.zip
   scripts/release_assets.sh v0.0.0 HEAD
   ```

   Done when it prints `release assets: 7 files in dist/SHA256SUMS.txt`. Then delete `dist/` and `RELEASE_NOTES.md`.

## Deferred updates

See [maintenance deferrals](maintenance-deferrals.md):

- DEF-002, open: `rodio` stays at 0.22.2 (latest stable 0.23.0), because Bevy 0.20.1 builds 0.22.2 and the sink tests
  need Bevy's own `rodio` types. It moves with the next Bevy release.
- DEF-003, open: `puppeteer` stays at 25.19.0 (latest stable 26.3.0), because `mermaid-cli` 12.2.0 accepts only version 25.
- DEF-004, open: the `katex` override stays at 0.18.10 (latest stable 0.19.4), because `mermaid-cli` 12.2.0 asks for
  `^0.18.10`. 0.19.4 would add a second copy, and 0.18.11 is marked deprecated by its authors.
- DEF-005, open: `flate2` stays at 1.1.11 (latest stable 1.2.0), because 1.2.0 is a day old and moves the code that
  unpacks PNG pictures to a new library with one owner. It is looked at again in the maintenance cycle of 0.11.0.
- DEF-001, closed on 2026-12-12: the `ttf-parser` advisory. The window title-bar font stack is no longer built.
