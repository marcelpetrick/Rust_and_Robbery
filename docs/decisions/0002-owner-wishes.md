# Decision record 0002: Owner wishes after the first playable build

Purpose: track every owner wish from 2026-12-10 as a requirement with an acceptance check.
Git history gives the timestamp. Status: **Planned**, **In progress**, **Done** (with evidence).

| ID | Wish | Priority | Acceptance check | Target | Status |
|---|---|---|---|---|---|
| WISH-001 | Capture short GIF clips of gameplay. | Should | `docs/media/*.gif` exist, are made by a documented, repeatable command from the autoplay run, and the README shows one. | v0.1.0 | Planned |
| WISH-002 | A user manual `docs/user_manual.md`: how to play, controls, tips, and how the manual and its pictures are created. | Must | File exists, passes Markdown lint and link check, and matches the current controls. | v0.1.0 | Planned |
| WISH-003 | All README badges are green. | Must | CI, license, release, line coverage, branch coverage and mutation badges show passing values from CI on `main`. | v0.1.0 | Planned |
| WISH-004 | First GitHub release made by the pipeline. | Must | Tag `v0.1.0` triggers `release.yml`; the release has Linux and Windows archives, `SHA256SUMS.txt`, an SBOM and generated notes. | v0.1.0 | Planned |
| WISH-005 | The first two real missions after the tutorial, for example inspect a mansion and grab a thing. | Must | Mission 1 (mansion) and mission 2 are playable after the tutorial in fixed order, each with a briefing, a target item, loot and an exit; headless tests reach mission complete. | v0.2.0 | Planned |
| WISH-006 | Cats stroll around. Annoyed cats hiss and scream, and that can alert guards. Waiting near a cat calms it; sometimes it rubs on the player's legs. | Should | Rule tests: annoyance rises with fast or close movement and falls while the player waits; a scream is a noise event guards can hear; leg rub happens only when calm. | v0.2.0 | Planned |
| WISH-007 | Dogs get suspicious and may bark. Meat pieces calm dogs. | Should | Rule tests: a dog's suspicion rises with the player's smell and sight and noise; a bark is a noise event; thrown or dropped meat distracts and calms. | v0.2.0 | Planned |
| WISH-008 | The first time the player meets each kind of animal, a short explanation appears. | Should | Test: the explanation shows once per animal kind and is saved with the game. | v0.2.0 | Planned |
| WISH-009 | A medieval-style font that may be used without royalties. | Should | Font bundled with its license file and recorded in `docs/provenance.md`; license allows bundling with GPL software. | v0.2.0 | Planned |
| WISH-010 | Everything works, is tested and verified: 100% line and 100% branch coverage, mutation score at least 80%. | Must | `./localPipeline.sh coverage` gate set to 100% line and branch; `./localPipeline.sh mutants` gate at 80%; both green in CI on `main`. | v0.1.0 | Planned |
| WISH-011 | The C4 architecture documentation is complete and kept up to date with the code. | Must | `docs/architecture.md` has context, container and component views for both crates that match the modules in the source tree; reviewed at each release. | v0.1.0 | Planned |
| WISH-012 | Mermaid diagrams use colour. | Should | Every Mermaid diagram defines colour classes or styles, and renders in the pipeline's `mermaid` stage. | v0.1.0 | Planned |
| WISH-013 | A night sky with stars and a visible moon that matches the moonlight direction. | Should | Screenshot review shows stars and the moon in the sky; a test checks the moon disc lies along the moonlight direction and the star field is seeded and deterministic. | v0.2.0 | Planned |
| WISH-014 | Local fog: small, low patches of mist in places (yard corners, garden, river), not only uniform distance fog. | Should | Screenshot review shows separate fog patches; patches are placed from level data, are soft-edged, and cost is measured in the FPS counter. | v0.2.0 | Planned |
| WISH-015 | A journal on the J key that shows the current task, what to do next, with hints, and the tasks already done. | Must | Pressing J opens the journal over the game; it lists the active objective with a hint that names the player's real key bindings, optional objectives, and done items ticked; a headless test checks the journal text follows mission progress. | v0.1.0 | Planned |
| BUG-001 | The Quit button in the Esc pause menu does not close the game. | Must | Clicking Quit (and choosing Quit by keyboard) exits the application with code 0; a headless test checks that Quit sends the app-exit message. | v0.1.0 | Planned |
| WISH-021 | Good sound effects, for footsteps and more: Creative Commons samples or self-rendered. | Must | Every floor has its own footstep model with several takes; no take repeats twice in a row; analysis tests check spectra, clipping, DC offset and click-free ends; every clip is levelled to its bus. See [decision 0003](0003-sound-effects.md). | v0.2.0 | In progress |
| WISH-022 | Grass is quieter than stone or wood; wood creaks; stone goes clack-clack; falling things make noise. | Must | Rule tests order footstep loudness carpet < grass < earth < straw < wood < stone < gravel for every gait; some wooden steps creak as extra noise; stone steps have two hits 60 to 120 ms apart; a dropped body is heard by a guard in a headless test. | v0.2.0 | In progress |

## Notes and assumptions

- WISH-009: The owner asked for a Creative Commons font. Nearly all suitable free fonts use the SIL Open Font License 1.1 (OFL) instead. The OFL is royalty-free and explicitly allows bundling with any software, including GPL software. Assumption: an OFL font meets the intent. This changes DEC-IN-006 (no downloaded assets) for fonts only.
- WISH-005: The vision (MSN-001) names the merchant's mansion as the first mission. The second mission is a new, smaller job chosen from the vision's proposed list.
- WISH-021 and WISH-022: decisions, mix levels and open items are in [decision 0003](0003-sound-effects.md). Recorded CC0 samples were allowed, but no CC0 pack had been handed over on 2026-12-10, so the sounds stay synthesized for now.
- WISH-006 to WISH-008 extend AI-001 and AI-006: animals use the same noise events as guards, so a screaming cat or barking dog is heard through the normal hearing rules.
