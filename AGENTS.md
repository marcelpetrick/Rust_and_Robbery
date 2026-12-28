# Project instructions

Assign independent work and review to sub-agents in parallel when their scopes do not overlap. Give each agent a clear outcome and file scope. Integrate the results and run the combined checks in the main session.

Use a lower-cost model for clearly scoped, low-risk work such as listing references or applying a mechanical change with a clear check. Use a stronger model for unclear requirements, architecture, risky changes, and final review.

Ask an advisor for a recommendation when a project rule is unclear, conflicting, or clearly obsolete. The agent may replace obsolete guidance such as Python 2 with the latest compatible, supported stable release allowed by the project’s long-term support policy. Record the recommendation and reasoning. Ask a human to resolve incompatible stakeholder requirements or approve changes to required behavior.

Ask for user approval before choosing an implementation approach, changing agreed behavior, publishing material, expanding scope, or taking an irreversible action. Make routine decisions within an approved approach, such as naming a local variable.

Follow the documented project technologies. Record any new technology and why it fits before introducing it.

Use these languages and frameworks: Shell, Python, Rust. When a task clearly needs a more domain-specific language, such as a query, shader, build, or hardware description language, use it and record why.

Prefer open-source tools where feasible. Honor explicit exceptions from the project or user, and record why an exception is needed.

Write Unicode-compliant code. Read and write text as UTF-8. Do not assume one byte or one code point per visible character: count, cut, and compare text by grapheme where users see it, and normalize text before comparing it. Test with accents, non-Latin scripts, and emoji.

Use Semantic Versioning for releases. Bump MAJOR for an incompatible public API change, MINOR for backward-compatible functionality, and PATCH for backward-compatible fixes. Update the version and release notes when preparing a release.

Use established tools for the project’s language. For Python, use Ruff for linting and Black for formatting. Choose one formatter per language to avoid conflicting rewrites, and run lint and format checks in the pipeline.

Pin exact resolved dependency versions in version-controlled files. Use the most recent stable release of each library, framework, and toolchain, looked up in its registry, never a pre-release. Update regularly and keep each update only when the full pipeline passes. For each deferred update, record the requirement or failing check that blocks it.

Use Conventional Commits, for example `fix(parser): handle an empty field`. Keep each commit to one coherent change, include its tests, and put unrelated cleanup in a separate commit. Name the change and reference its requirement when one exists.

Keep the full commit message under 300 characters. Count the subject, body, footers, and all internal line breaks, including blank lines. The maximum is 299 characters.

Keep credentials out of committed files, commit messages, examples, logs, and generated artifacts. Use placeholders in examples and configure real secrets through the project’s approved secret store.

Write instructions like a flight manual. Use familiar words, short sentences, and concrete actions. Explain unfamiliar terms when they are needed, and state how the reader can see that each action is complete.

Record new user inputs and decisions in version-controlled Markdown under the project’s documentation directory. Link the intended outcome and decision rationale to a stable requirement, its implementation, an acceptance check, and the evidence. Use Git for the timestamp and make the checks reproducible from a clean checkout. Name the affected requirement ID in each commit message that implements or changes it.

Challenge requirements before implementation and review every atomic commit. Look for ambiguous goals, counterexamples, missing failure cases, and unsupported claims. Record the reviewed commit SHA, findings, evidence, and how each finding was resolved outside that commit. Reproduce the checks independently from a clean checkout when possible and mark any unverified claim. After each planning change and each implementation iteration, check that the result still fits the requirements and the plan, and repeat the review until it does or a person decides.

Keep a README.md in the repository root. Describe its purpose, installation, usage, how to build and test it, and its license. Show the user interface or output in screenshots, and replace them when it changes so they match the current release. Put at least three badges at the top: pipeline status, license, and latest release. Add coverage or other badges only when a check keeps them current.

License the project under GNU GPL v3 or later (GPL-3.0-or-later). Keep the full license text in LICENSE, start each source file with SPDX-License-Identifier: GPL-3.0-or-later, and check that every dependency license is compatible before adding it.

Release from a version tag through the pipeline, not from a developer machine. Build from the tagged commit and attach: the build artifacts for every supported target; a SHA-256 checksum file for those artifacts; a software bill of materials (SBOM) in SPDX or CycloneDX format; a changelog generated from the Conventional Commits since the previous release.

Keep the requirements in version-controlled Markdown. Give each one a unique ID, its source, a priority, and a testable acceptance criterion. Resolve ambiguous or conflicting requirements before implementing them and record each assumption. Map every requirement to the unit, integration, end-to-end, or acceptance tests that verify it, and review the list whenever the scope changes.

Write unit tests for isolated behavior. Check important results, edge cases, and errors with small, repeatable inputs.

Write integration tests for interactions across real module, process, or storage boundaries. Use controlled fixtures and verify the inputs, outputs, and failures on each side of the boundary.

Run end-to-end tests through the normal entry point of a built application. Follow a complete user journey and check its final result and important failure paths.

Agree on an observable acceptance check for each user outcome. Run it under the stated conditions and link the result to its requirement. Automate each check and run it in the pipeline; for any check that stays manual, record why.

Prefer repeatable automated checks. Start with the project’s declared list of supported build targets, then compare it with CI jobs and their results. Build and test each supported target, flag missing or skipped results, and document any manual checks and why they remain.

Run a GitHub Actions pipeline (.github/workflows/) on every push and pull request. Build the project and run lint and format checks for every language in the repository, including Markdown, shell scripts, YAML, and the workflow files themselves. Fail the pipeline on any finding.

Run mutation testing on unit tests by deliberately changing behavior, including known return values. Report surviving mutations and investigate whether they expose missing assertions or equivalent behavior.

Require at least 99% executable-line coverage of project-owned production source. Exclude tests, dependencies, and generated outputs. Document and justify any further exclusions before enabling the gate. Join coverage from the required suites and compare executed lines divided by eligible lines without rounding. Fail below the minimum and pass at or above it. Treat the minimum as a floor: cover new code as completely as practical and justify each line left untested.

Start from a clean clone. Obtain pinned dependencies, configure the environment, build from repository sources, run every applicable pipeline job, and inspect the results for all declared targets. Document external prerequisites and required secret names, and run without relying on a developer machine or untracked files.

Provide localPipeline.sh in the repository root. From a fresh clone it installs the pinned dependencies, configures and builds the project, and runs every test, lint, and analysis step. It stops with a nonzero exit code at the first failure. CI calls the same script, so a local pass predicts the CI result.

For each new behavior or defect, write one test first and confirm that it fails for the expected reason. Make the smallest change that passes it, then refactor and rerun the relevant suite. Keep the test runnable against both the prior and changed behavior.

Document the architecture with C4. Start with a system context view showing users, the system boundary, and external systems. Use a container view for applications, data stores, and their responsibilities. Add component or code views when a design question needs them, and verify every relationship against the documented design or revision.

Keep editable Mermaid blocks in version-controlled Markdown. State each diagram’s purpose and label its relationships. For C4 views, state the view level and scope. Verify the diagram renders in the intended viewer and update it when the architecture changes.

## Project notes

These notes add project facts to the rules above. They were recorded on 2026-12-11.

- The repository uses SHA-256 object IDs. Use the `git` command line. Tools built on libgit2, such as git-cliff,
  cannot open the repository. Release notes come from `scripts/release_notes.py`, badges from `scripts/publish_badges.sh`.
- Coverage gates: line coverage at least 99%; branch coverage is a ratchet that started at 92%, stood at 93% from 0.4.0 and at 94% from 0.5.2, and stands at 99% since 0.6.0. It never falls.
- Mutation testing is postponed by the owner. Do not run it until the owner says "now we do mutation testing".
  CI runs the mutation job only when it is started by hand.
- Run the slow end-to-end suite once per batch of commits and in CI, not after every commit.
- Record every owner wish in `docs/decisions/0002-owner-wishes.md` and keep `docs/plan.md` current.
- Rebuild before you run the game (`cargo run`). An old binary in `target/` can show fixed bugs.
- Keep work branches in separate Git worktrees next to the repository (`../RR_wt_<name>`) and merge them in batches.
- Order of work for a release (recorded 2026-12-11; step 3 added by the owner on 2026-12-12):
  1. Write a plan file in the integration branch (`plans/v<version>.md`): verdict, why, environment as checked,
     decisions table, open questions, studies, the commits, a checklist (do, expected, check, abort), rollback, risks,
     follow-ups. Keep its status line current with date and time.
  2. Red-team the plan in a fresh context. Fix every real hole and repeat until no HIGH or MEDIUM finding is left.
  3. Run studies: small prototypes, measurements or code reading that answer the plan's open questions and risky
     assumptions; record question, method, result and decision in the plan. Implement only after the studies
     (owner, 2026-12-12).
  4. Implement each stream on its own branch, test first. Review each branch in a fresh context with a risk-based
     branch review and a code review. Fix every HIGH and MEDIUM finding in the branch before it merges.
  5. Merge the streams into one integration branch, run `./localPipeline.sh` once for the batch, refresh screenshots.
     Before the bump, check that the release build is heard (WISH-021): record the monitor of the silent output
     (`parec --device=rr_silent.monitor`) for 10 s without the game, then during an offscreen autoplay run of the
     release build whose sound goes to `rr_silent` (owner, Q42, 2026-12-24). Done when the first recording reads RMS 0
     and the second RMS > 0. This check is manual, because CI runners have no sound device.
  6. The last commit bumps the version and the changelog. Fast-forward `main`, wait for green CI, then tag.
- Open owner questions go into `questions.md` in the main checkout with a proposed answer; the owner edits an answer
  to change it (owner, 2026-12-12).
- Performance (owner, 2026-12-12, WISH-046): after every five commits on the integration branch, run a profiling
  run (CPU profile and frame times of each level, start-up time) and record it in `docs/performance.md`. Fix hot spots
  with a test or benchmark that shows the gain.
- Faster releases (owner, 2026-12-28): while a release is built, run only the compile check, the linter and the tests of
  the changed part. Run the full pipeline, the end-to-end journeys, coverage, pictures and clips once at the end of the
  release, then fix and repeat until all are green. Profile once per release instead of after every five commits. Tag as
  soon as the candidate branch is green and `main` points to the same commit. Nothing is published before that green run.
- Clean up after each batch: remove merged worktrees, their `target/` folders and temporary files. Keep unmerged work.
  Also clean up between steps when a stream has merged or a scratch file is no longer needed.
- Release cadence (owner, 2026-12-12): make an intermediate public release after about every tenth commit on the
  integration branch, once it is green. A release with new features bumps MINOR, a release with fixes only bumps PATCH.
- Version numbers (owner, 2026-12-12): never raise MAJOR (for example to 1.0.0); only the owner does that. The
  coordinator changes only MINOR and PATCH.
- Each public release (owner, 2026-12-12) refreshes the README, the manual, the screenshots and the GIF clips, and
  adds its row to the gallery (`docs/gallery.md`, WISH-055).
- Work loop (owner, 2026-12-12): plan ahead with ideas that make the game nicer, implement them, review, and repeat.
  New ideas go into the next plan file and, once the owner agrees, into `docs/decisions/0002-owner-wishes.md`.
- Release in steps (owner, 2026-12-11): publish a public GitHub release as soon as a batch of streams is merged and
  green, so people can follow the progress. The newest plan file under `plans/` lists the next steps.
- Branches (owner, 2026-12-12): once a release tag is set, delete the branches whose work it contains, local and on
  GitHub. Keep branches with unreleased work and the `badges` branch that holds the badge data.
- Security (owner, 2026-12-12): Dependabot alerts are on for the repository. Check them before each release, next to
  `cargo audit` and `cargo deny`, and record any alert that cannot be fixed in `docs/maintenance-deferrals.md`.
- Maintenance (owner, 2026-12-12): each release also runs the maintenance cycle: exact pins and the latest stable
  dependencies, Dependabot, docs and C4 views checked against the code, README and badges, root folder tidy,
  cleanup. Mutation testing stays out until the owner says so.
- Badges (owner, 2026-12-12): the README carries many badges, each kept current by CI or read live from the
  repository (no badge with a value typed by hand).
- Story (owner, 2026-12-12): the campaign has five real missions plus the training yard, tied by one plot. Each new
  mission gets a plot review in a fresh context ("does the plot fit?") before it is built.
- Sub-agents work in their own worktree and never commit. The coordinator commits, reviews and merges.
- Sound checks (owner, 2026-12-14; Q42, 2026-12-24): the WISH-021 check of release step 5 records `rr_silent` and
  runs at every release. Any sound or speech check that plays on the speakers runs only when the owner says so, because
  the owner must unmute first. Every other run of the game on the owner's machine sends its sound to a null sink: `pactl load-module module-null-sink sink_name=rr_silent` once, then
  `PULSE_SINK=rr_silent PIPEWIRE_NODE=rr_silent` on each run (`plans/v0.7.0-look.md`, D74). Check with `pactl list sink-inputs`.
- Temporary files (owner, 2026-12-14): clean up scratch files, downloads and study builds between steps, not only at
  the end of a batch. Keep unmerged work and the data a later step needs.
- Third-party art (owner exception, 2026-12-11, "the game shall be impressive"): CC0 photo-scanned textures from
  ambientCG are allowed next to the generated ones. Each file is listed with its source in
  `crates/rr_game/assets/textures/SOURCES.md`. Audio stays self-rendered or CC0.

Made with AgentsTemplateMaker v0.7.0 from <https://github.com/marcelpetrick/AgentsTemplateMaker>
