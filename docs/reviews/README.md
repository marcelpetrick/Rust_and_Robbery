# Review records

A review record is the written result of one independent review of one stream branch, and of the fix pass that followed it. AGENTS.md asks for a review of every atomic commit, with the reviewed commit SHA, the findings, the evidence, and how each finding was resolved outside the reviewed commit. Each file here covers one stream of one release, or the review rounds over a whole release, and is named `v<version>-<stream>.md`. It names the reviewed branch and head SHA, the date, the scope, the checks with their results, and what was not verified. Its findings table has the columns `#`, severity (HIGH, MEDIUM, LOW or not rated), category (Code or Architecture), a one-sentence summary, the resolution, and the fix commit that resolved the finding. Every HIGH and MEDIUM finding is fixed in the stream branch before it merges. Short SHAs in the tables are the first seven characters of the full SHA-256 object ID; `git show <sha>` shows each one.

| Release | Stream | Record |
| --- | --- | --- |
| v0.4.0 | Journal on J | [v0.4.0-journal.md](v0.4.0-journal.md) |
| v0.4.0 | Cats, dogs and meat | [v0.4.0-animals.md](v0.4.0-animals.md) |
| v0.4.0 | About page | [v0.4.0-about.md](v0.4.0-about.md) |
| v0.4.0 | Free choice of jobs, numbered tutorial and one voice (story) | [v0.4.0-story.md](v0.4.0-story.md) |
| v0.5.0 | Prop models (models2) | [v0.5.0-models2.md](v0.5.0-models2.md) |
| v0.5.0 | Trees, bushes and hedges | [v0.5.0-foliage.md](v0.5.0-foliage.md) |
| v0.5.0 | Fixtures (models2-fixtures) | [v0.5.0-models2-fixtures.md](v0.5.0-models2-fixtures.md) |
| v0.5.0 | Guard bodies and peg legs (guards2) | [v0.5.0-guards2.md](v0.5.0-guards2.md) |
| v0.5.0 | 0.4.0 points against 0.5.0 colliders (B8) | [v0.5.0-b8.md](v0.5.0-b8.md) |
| v0.5.1 | Sound reaches the audio output (sound) | [v0.5.1-sound.md](v0.5.1-sound.md) |
| v0.5.1 | Missions start with the best gear (kit) | [v0.5.1-kit.md](v0.5.1-kit.md) |
| v0.5.2 | Hardening of guards, save, menu, sound and scripts | [v0.5.2-hardening.md](v0.5.2-hardening.md) |
| v0.5.2 | Screenshots and clips of the release | [v0.5.2-media.md](v0.5.2-media.md) |
| v0.6.0 | Review rounds over the release and the harp branch | [v0.6.0-review-rounds.md](v0.6.0-review-rounds.md) |
| v0.6.0 | Screenshots and clips of the release | [v0.6.0-media.md](v0.6.0-media.md) |
| v0.6.1 | A quit soon after the start ends cleanly (BUG-003) | [v0.6.1-quit.md](v0.6.1-quit.md) |
| v0.7.0 | Graphics presets (WISH-033) | [v0.7.0-graphics.md](v0.7.0-graphics.md) |
| v0.7.0 | Photo-scanned textures (WISH-029) | [v0.7.0-textures.md](v0.7.0-textures.md) |
| v0.7.0 | Scanned wool, linen, iron, chainmail and rope (WISH-038) | [v0.7.0-textures2.md](v0.7.0-textures2.md) |
| v0.7.0 | Saves in the platform data folder (WISH-081) | [v0.7.0-savedir.md](v0.7.0-savedir.md) |
| v0.7.0 | Tuning of the look (WISH-083) | [v0.7.0-look.md](v0.7.0-look.md) |
| v0.7.0 | Gameplay pictures in the README (WISH-082) | [v0.7.0-media.md](v0.7.0-media.md) |
| v0.7.0 | The release candidate: merges and interplay | [v0.7.0-release.md](v0.7.0-release.md) |
| v0.8.0 | Clean pictures and the README front page (WISH-082) | [v0.8.0-pictures.md](v0.8.0-pictures.md) |
| v0.8.0 | The combat design (WISH-068, study S1) | [v0.8.0-combat-design.md](v0.8.0-combat-design.md) |
| v0.8.0 | Study of a quit while the window is minimised (Q51), and one quit wait for a player too (BUG-004) | [v0.8.0-quit.md](v0.8.0-quit.md) |
| v0.8.0 | Graphics page and old-saves notice (WISH-084, WISH-085) | [v0.8.0-menu.md](v0.8.0-menu.md) |
| v0.8.0 | Weapons: blows, bow and arrow keys (WISH-034, WISH-035) | [v0.8.0-weapons.md](v0.8.0-weapons.md) |
| v0.8.0 | The swept arc (WISH-067, study S4), merged into `rc/v0.9.0` with K1a | [v0.8.0-arc-study.md](v0.8.0-arc-study.md) |
| v0.8.0 | The merges of the swing fix, the maintenance cycle and the weapons port, and the 0.7.0 save tests | [v0.8.0-merges.md](v0.8.0-merges.md) |
| v0.8.0 | Guards at arm's length and a walk grid per floor (WISH-057, BUG-005) | [v0.8.0-guards.md](v0.8.0-guards.md) |
| v0.8.0 | The bow string, the aim of the drawn arrow and the free crosshair (WISH-054) | [v0.8.0-bow.md](v0.8.0-bow.md) |
| v0.8.0 | The release candidate: findings and their resolution | [v0.8.0-release.md](v0.8.0-release.md) |
| v0.8.1 | SPDX and CycloneDX parts lists (WISH-087) | [v0.8.1-sbom.md](v0.8.1-sbom.md) |
| v0.9.0 | Blows that land, the hit sound and the flinch (WISH-067) | [v0.9.0-hits.md](v0.9.0-hits.md) |
| v0.9.0 | Rusty metal and old walls (WISH-088, WISH-089) | [v0.9.0-wear.md](v0.9.0-wear.md) |
| v0.9.0 | Hands on the grips, cuts and gloves (WISH-034, WISH-058) | [v0.9.0-swing.md](v0.9.0-swing.md) |
| v0.9.0 | The weapons look list and BUG-002 (WISH-053, BUG-002) | [v0.9.0-weapons.md](v0.9.0-weapons.md) |
| v0.9.0 | The doors: doorways 1.0 m wide, climbs that end on top, the link doors and a way past Gustav (BUG-006 to BUG-009, WISH-081) | [v0.9.0-doors.md](v0.9.0-doors.md) |
| v0.9.0 | Fire arrows to find in the warehouse, and a lead roof that looks like lead (WISH-035, WPN-006) | [v0.9.0-fire-arrows.md](v0.9.0-fire-arrows.md) |
| v0.9.0 | Numbers of wounds, guard attacks and falls (N1) | [v0.9.0-numbers.md](v0.9.0-numbers.md) |
| v0.9.0 | The release candidate: findings and their resolution | [v0.9.0-release.md](v0.9.0-release.md) |
| v0.10.0 | Wound points, mail, the slower wounded guard, sight at the blow and sword lines (WISH-072) | [v0.10.0-wounds.md](v0.10.0-wounds.md) |
| v0.10.0 | The slow drawn bow, arrow zones scaled to the guard, draw power and the flinch of an arrow wound (WISH-072, Q81, Q84) | [v0.10.0-bow.md](v0.10.0-bow.md) |
| v0.10.0 | What every surface is made of, the drop rule, and arrows that drop, break, stay and are picked up (WISH-073, Q85, Q86) | [v0.10.0-arrows.md](v0.10.0-arrows.md) |
| v0.11.0 | Study: the duel model of the fight, kept as a script (S2, WISH-068) | [v0.11.0-duel-model.md](v0.11.0-duel-model.md) |
| v0.11.0 | Study: guards who walk stairs (S1, WISH-086) | [v0.11.0-stairs-study.md](v0.11.0-stairs-study.md) |
| v0.11.0 | Studies: the saved fight, block timing and the journeys (S3, S4, S6) | [v0.11.0-fight-studies.md](v0.11.0-fight-studies.md) |
| v0.11.0 | Study: the guard's drawn weapon, his poses and the tip of his blade (S5) | [v0.11.0-pose-study.md](v0.11.0-pose-study.md) |
| v0.11.0 | Study: which tops no guard reaches, and the cost of asking (S7) | [v0.11.0-reach-study.md](v0.11.0-reach-study.md) |
| v0.11.0 | The guards' fight: wind-up, strike and recovery (F1a, WISH-068) | [v0.11.0-fight.md](v0.11.0-fight.md) |
| v0.11.0 | The drawn weapon and the poses of the fight (F4, WISH-068) | [v0.11.0-guard-poses.md](v0.11.0-guard-poses.md) |
| v0.11.0 | The grunt, the whoosh, the thud and the clang (F4 and F3, WISH-068) | [v0.11.0-fight-sounds.md](v0.11.0-fight-sounds.md) |
