// SPDX-License-Identifier: GPL-3.0-or-later
//! Campaign tests: mission order, authored data and the two mission levels.

use super::layout::{AnimalKind, GuardRole, ItemRole, PieceKind, p};
use super::nav::{NavGrid, check_layout, check_route};
use super::*;
use crate::animal::AnimalId;
use crate::mission::{OPTIONAL_OBJECTIVE_BONUS, SUCCESS_BONUS, mission_reward};

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

fn real_layout(id: MissionId) -> Layout {
    layout(id).expect("missions after the tutorial have a layout")
}

#[test]
fn missions_follow_the_fixed_order() {
    assert_eq!(
        MissionId::ALL,
        [
            MissionId::Tutorial,
            MissionId::Mansion,
            MissionId::Warehouse
        ]
    );
    assert_eq!(MissionId::Tutorial.next(), Some(MissionId::Mansion));
    assert_eq!(MissionId::Mansion.next(), Some(MissionId::Warehouse));
    assert_eq!(MissionId::Warehouse.next(), None);
    assert_eq!(MissionId::Tutorial.previous(), None);
    assert_eq!(MissionId::Mansion.previous(), Some(MissionId::Tutorial));
    assert_eq!(MissionId::Warehouse.previous(), Some(MissionId::Mansion));
}

#[test]
fn ids_are_stable_strings() {
    assert_eq!(MissionId::Tutorial.as_str(), "tutorial");
    assert_eq!(MissionId::Mansion.as_str(), "mansion");
    assert_eq!(MissionId::Warehouse.as_str(), "warehouse");
    assert_eq!(MissionId::Mansion.to_string(), "mansion");
    for id in MissionId::ALL {
        assert_eq!(id.as_str().parse::<MissionId>(), Ok(id));
        assert_eq!(
            serde_json::to_string(&id).unwrap(),
            format!("\"{}\"", id.as_str())
        );
    }
}

#[test]
fn parsing_is_exact() {
    for bad in [
        "",
        "Mansion",
        " mansion",
        "mansion ",
        "manor",
        "lagerhaus 🏚️",
    ] {
        assert_eq!(
            bad.parse::<MissionId>(),
            Err(UnknownMission(bad.to_owned())),
            "{bad:?}"
        );
    }
    assert_eq!(
        UnknownMission("manor".to_owned()).to_string(),
        "unknown mission \"manor\" (expected tutorial, mansion or warehouse)"
    );
}

#[test]
fn mission_titles_contacts_and_targets() {
    let t = mission_def(MissionId::Tutorial);
    assert_eq!(t.id, MissionId::Tutorial);
    assert_eq!(t.title, "Old Benedikt's Practice Yard");
    assert_eq!(t.contact, "Old Benedikt");
    // The lucky spoon is worth five crowns.
    assert_eq!(t.loot_target, 5);
    let m = mission_def(MissionId::Mansion);
    assert_eq!(m.id, MissionId::Mansion);
    assert_eq!(m.title, "The Merchant's Mansion");
    assert_eq!(m.contact, "Mother Wrenna");
    assert_eq!(m.loot_target, 300);
    let w = mission_def(MissionId::Warehouse);
    assert_eq!(w.id, MissionId::Warehouse);
    assert_eq!(w.title, "The Guild Warehouse");
    assert_eq!(w.contact, "Mother Wrenna");
    assert_eq!(w.loot_target, 250);
}

#[test]
fn objectives_in_journal_order() {
    let ids = |id| {
        mission_def(id)
            .objectives
            .iter()
            .map(|o| (o.id, o.optional))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(MissionId::Tutorial),
        vec![
            ("spoon", false),
            ("leave", false),
            ("goblet", true),
            ("purse", true)
        ]
    );
    assert_eq!(
        ids(MissionId::Mansion),
        vec![
            ("silver_reliquary", false),
            ("escape", false),
            ("love_letters", true),
            ("no_alarm", true),
        ]
    );
    assert_eq!(
        ids(MissionId::Warehouse),
        vec![
            ("toll_seal", false),
            ("escape", false),
            ("smuggling_ledger", true),
            ("no_alarm", true),
        ]
    );
    let m = mission_def(MissionId::Mansion);
    assert_eq!(
        m.objectives[0].text,
        "Steal the Silver Reliquary Box from the upstairs study."
    );
    assert_eq!(
        m.objectives[2].text,
        "Find the Embarrassing Love Letters hidden in the library."
    );
}

#[test]
fn briefings_are_120_to_200_words_and_name_the_target() {
    assert_eq!(
        words(mission_def(MissionId::Tutorial).briefing),
        WORDS_TUTORIAL
    );
    assert_eq!(
        words(mission_def(MissionId::Mansion).briefing),
        WORDS_MANSION
    );
    assert_eq!(
        words(mission_def(MissionId::Warehouse).briefing),
        WORDS_WAREHOUSE
    );
    for n in [WORDS_TUTORIAL, WORDS_MANSION, WORDS_WAREHOUSE] {
        assert!((120..=200).contains(&n), "{n}");
    }
    let brief = |id| mission_def(id).briefing;
    assert!(brief(MissionId::Mansion).contains("Silver Reliquary Box"));
    assert!(brief(MissionId::Mansion).contains("Albrecht Fuchs"));
    assert!(brief(MissionId::Warehouse).contains("Harbour Toll Seal"));
    // WISH-037: each briefing first says what the job is.
    assert!(brief(MissionId::Mansion).contains("The job: steal the Silver Reliquary Box"));
    assert!(brief(MissionId::Warehouse).contains("The job: steal the Harbour Toll Seal"));
}

const WORDS_TUTORIAL: usize = 195;
const WORDS_MANSION: usize = 192;
const WORDS_WAREHOUSE: usize = 182;

#[test]
fn the_tutorial_briefing_explains_the_lessons_and_agrees_with_the_objectives() {
    // WISH-037: the lessons go in order, the keys show them, and the last
    // lesson is the same spoon and gate as the required objectives.
    let t = mission_def(MissionId::Tutorial);
    for needle in [
        "eleven lessons",
        "in order",
        "{inventory}",
        "{journal}",
        "lucky spoon",
        "leave by the gate unseen",
        "Gerald",
    ] {
        assert!(t.briefing.contains(needle), "{needle}");
    }
    for stale in ["purse", "Ulf"] {
        assert!(!t.briefing.contains(stale), "{stale}");
    }
    let required: Vec<&str> = t
        .objectives
        .iter()
        .filter(|o| !o.optional)
        .map(|o| o.text)
        .collect();
    assert_eq!(
        required,
        [
            "Take Benedikt's lucky spoon",
            "Leave through the gate unseen, once every lesson is done"
        ]
    );
    let last = crate::mission::TutorialStep::LAST.title();
    assert!(
        last.contains("lucky spoon") && last.contains("gate unseen"),
        "{last}"
    );
}

#[test]
fn the_tutorial_briefing_names_every_lesson_that_counts_only_in_its_turn() {
    // WISH-037: the briefing and the rule must agree. Each lesson that
    // cannot be done early is named in the briefing's exception.
    use crate::mission::TutorialStep as S;
    let in_turn: Vec<S> = S::ALL
        .into_iter()
        .filter(|s| !s.can_be_done_early())
        .collect();
    let named = |s: S| match s {
        S::SneakPastGuard => "sneaking past Gerald",
        S::GrabLootAndLeave => "the last one",
        other => panic!("{other:?} counts only in its turn; name it in the briefing"),
    };
    assert_eq!(in_turn.len(), 2, "{in_turn:?}");
    let exception = format!("except {} and {}.", named(in_turn[0]), named(in_turn[1]));
    let briefing = mission_def(MissionId::Tutorial).briefing;
    assert!(
        briefing.contains(&format!("I tick it anyway, {exception}")),
        "{briefing}"
    );
}

#[test]
fn every_required_objective_has_advice_and_extras_have_none() {
    for id in MissionId::ALL {
        let objectives = mission_def(id).objectives;
        assert_eq!(objectives.iter().filter(|o| !o.optional).count(), 2, "{id}");
        for o in &objectives {
            if o.optional {
                assert_eq!(o.hint, None, "{id} {}", o.id);
            } else {
                let hint = o.hint.unwrap_or_default();
                assert!(hint.chars().count() > 40, "{id} {}: {hint}", o.id);
            }
        }
    }
    // The tutorial's objectives are the one yard list.
    assert_eq!(
        mission_def(MissionId::Tutorial).objectives,
        YARD_OBJECTIVES.to_vec()
    );
    assert_eq!(
        mission_def(MissionId::Warehouse).objectives[1].hint,
        Some(
            "Get down to the rowing boat at the quay steps. Press {map} for the way. The water is not the way."
        )
    );
}

#[test]
fn objective_def_becomes_an_open_objective() {
    let def = ObjectiveDef {
        id: "seal",
        text: "Take the seal.",
        hint: None,
        optional: true,
    };
    let o = def.to_objective();
    assert_eq!(o.id, "seal");
    assert_eq!(o.text, "Take the seal.");
    assert!(o.optional);
    assert!(!o.done);
}

#[test]
fn new_mission_state_is_open_with_the_loot_target() {
    let s = new_mission_state(MissionId::Mansion);
    assert_eq!(s.loot_target, 300);
    assert_eq!(s.loot_collected, 0);
    let ids: Vec<&str> = s.objectives.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(
        ids,
        ["silver_reliquary", "escape", "love_letters", "no_alarm"]
    );
    assert!(s.objectives.iter().all(|o| !o.done));
    assert_eq!(
        s.objectives.iter().filter(|o| o.optional).count(),
        2,
        "letters and no-alarm"
    );
    assert_eq!(new_mission_state(MissionId::Warehouse).loot_target, 250);
    let yard = new_mission_state(MissionId::Tutorial);
    assert_eq!(yard.objectives.len(), 4);
    assert_eq!(yard.loot_target, 5);
}

#[test]
fn outcome_and_debrief() {
    let def = mission_def(MissionId::Warehouse);
    let mut s = new_mission_state(MissionId::Warehouse);
    s.add_loot(400);
    assert_eq!(outcome(&s), Outcome::Incomplete, "loot alone is not enough");
    assert_eq!(def.debrief(Outcome::Incomplete), None);
    s.complete("toll_seal");
    assert_eq!(outcome(&s), Outcome::Incomplete);
    s.complete("escape");
    assert_eq!(outcome(&s), Outcome::Success);
    assert_eq!(def.debrief(Outcome::Success), Some(def.debrief_success));
    let mut short = new_mission_state(MissionId::Warehouse);
    short.complete("toll_seal");
    short.complete("escape");
    short.add_loot(249);
    assert_eq!(outcome(&short), Outcome::Partial);
    assert_eq!(def.debrief(Outcome::Partial), Some(def.debrief_partial));
    short.add_loot(1);
    assert_eq!(outcome(&short), Outcome::Success, "250 meets the target");
    assert_ne!(def.debrief_success, def.debrief_partial);
}

#[test]
fn tutorial_has_no_layout_here() {
    assert_eq!(layout(MissionId::Tutorial), None);
}

#[test]
fn both_layouts_are_consistent() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let issues = check_layout(&real_layout(id));
        assert_eq!(issues, Vec::new(), "{id}: {issues:?}");
    }
}

#[test]
fn target_and_optional_items_match_the_objectives() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let def = mission_def(id);
        let l = real_layout(id);
        let required: Vec<&str> = def
            .objectives
            .iter()
            .filter(|o| !o.optional)
            .map(|o| o.id)
            .collect();
        let optional: Vec<&str> = def
            .objectives
            .iter()
            .filter(|o| o.optional)
            .map(|o| o.id)
            .collect();
        let targets: Vec<&str> = l.items_with(ItemRole::Target).map(|i| i.id).collect();
        assert_eq!(targets, [required[0]], "{id}");
        for item in l.items_with(ItemRole::Optional) {
            assert!(optional.contains(&item.id), "{id}: {}", item.id);
        }
    }
}

#[test]
fn mansion_items_and_values() {
    let l = real_layout(MissionId::Mansion);
    assert_eq!(l.name, "The Fuchs Mansion, Linden Row");
    let target = l.item("silver_reliquary").unwrap();
    assert_eq!(target.name, "Silver Reliquary Box");
    assert_eq!(target.value, 200);
    assert!(
        l.piece("study")
            .unwrap()
            .covers_xz(target.pos.x, target.pos.z),
        "the box is in the upstairs study"
    );
    let letters = l.item("love_letters").unwrap();
    assert_eq!(letters.name, "Embarrassing Love Letters");
    assert!(
        l.piece("library")
            .unwrap()
            .covers_xz(letters.pos.x, letters.pos.z)
    );
    let loot: u32 = l
        .items
        .iter()
        .filter(|i| matches!(i.role, ItemRole::Target | ItemRole::Loot))
        .map(|i| i.value)
        .sum();
    assert_eq!(loot, 635);
    assert_eq!(l.items_with(ItemRole::Key).count(), 3);
    assert_eq!(l.items.len(), 14);
    let key = l.item("strongbox_key").unwrap();
    assert_eq!(key.value, 0);
    assert!(l.piece("bedroom").unwrap().covers_xz(key.pos.x, key.pos.z));
}

#[test]
fn warehouse_items_and_values() {
    let l = real_layout(MissionId::Warehouse);
    assert_eq!(l.name, "The Harbour Guild Warehouse, Salt Quay");
    let seal = l.item("toll_seal").unwrap();
    assert_eq!(seal.name, "Harbour Toll Seal");
    assert_eq!(seal.value, 150);
    assert!(l.piece("office").unwrap().covers_xz(seal.pos.x, seal.pos.z));
    let loot: u32 = l
        .items
        .iter()
        .filter(|i| matches!(i.role, ItemRole::Target | ItemRole::Loot))
        .map(|i| i.value)
        .sum();
    assert_eq!(loot, 550);
    assert_eq!(l.items_with(ItemRole::Key).count(), 2);
    assert_eq!(l.items.len(), 14);
}

/// The warehouse's bundles of arrows: id, kind and count.
fn arrow_bundles(l: &Layout) -> Vec<(&'static str, crate::inventory::ArrowKind, u32)> {
    l.items
        .iter()
        .filter_map(|i| match i.role {
            ItemRole::Arrows { kind, count } => Some((i.id, kind, count)),
            _ => None,
        })
        .collect()
}

/// True when `route` of `l` reaches the item `id`: the item stands in for
/// the target, which `check_route` follows.
fn route_reaches(l: &Layout, route: &str, id: &str) -> bool {
    let mut l = l.clone();
    for item in &mut l.items {
        if item.role == ItemRole::Target {
            item.role = ItemRole::Loot;
        }
        if item.id == id {
            item.role = ItemRole::Target;
        }
    }
    let grid = NavGrid::new(&l);
    check_route(&l, &grid, l.route(route).unwrap()).target
}

#[test]
fn the_warehouse_hides_two_bundles_of_fire_arrows() {
    use crate::inventory::{ARROW_STACK_LIMIT, ArrowKind::Fire};
    let l = real_layout(MissionId::Warehouse);
    assert_eq!(
        arrow_bundles(&l),
        vec![("signal_arrows", Fire, 3), ("lookouts_arrows", Fire, 4)]
    );
    let total: u32 = arrow_bundles(&l).iter().map(|b| b.2).sum();
    assert!(total <= ARROW_STACK_LIMIT, "{total}");
    // Arrows are no loot: they add nothing to the loot of a route.
    assert!(
        arrow_bundles(&l)
            .iter()
            .all(|b| l.item(b.0).unwrap().value == 0)
    );
    // The signal arrows lie on the quay against the chandlery's wall,
    // straight ahead of the spawn, a short detour from either route.
    let signal = l.item("signal_arrows").unwrap();
    assert_eq!(signal.pos, p(19.25, 0.0, 8.5));
    assert!(
        l.piece("quay")
            .unwrap()
            .covers_xz(signal.pos.x, signal.pos.z)
    );
    assert!((signal.pos - l.spawn).len() < 13.0);
    assert!(route_reaches(&l, "roof_skylight", "signal_arrows"));
    assert!(route_reaches(&l, "loading_door", "signal_arrows"));
    // Sigrun turns 3.5 m from them: a guard is near.
    let sigrun = &l.guards[1];
    assert_eq!(sigrun.name, "Sigrun");
    let turn = (sigrun.route[1] - signal.pos).len();
    assert!((turn - 3.47).abs() < 0.01, "{turn}");
    // The lookout's arrows lie on the roof, in its south-east corner, off
    // the roof route's way from the drainpipe to the skylight, and only
    // the roof route gets there.
    let lookout = l.item("lookouts_arrows").unwrap();
    assert_eq!(lookout.pos, p(10.25, 8.0, 6.25));
    assert!(
        l.piece("roof")
            .unwrap()
            .covers_xz(lookout.pos.x, lookout.pos.z)
    );
    assert!(route_reaches(&l, "roof_skylight", "lookouts_arrows"));
    assert!(!route_reaches(&l, "loading_door", "lookouts_arrows"));
    let way = [l.links[0].to, l.links[1].from];
    assert_eq!((l.links[0].id, l.links[1].id), ("drainpipe", "skylight"));
    let off = (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0;
            (way[0] + (way[1] - way[0]) * t - lookout.pos).len()
        })
        .fold(f32::INFINITY, f32::min);
    assert!(off > 14.0, "{off}");
    // Matthias keeps his lookout on the same roof.
    let matthias = &l.guards[3];
    assert_eq!(matthias.name, "Matthias");
    assert!(
        matthias
            .route
            .iter()
            .all(|w| (w.y - lookout.pos.y).abs() < 1e-6)
    );
    // Both lie in the dark, so their own glow is what shows them.
    for (id, ..) in arrow_bundles(&l) {
        let at = l.item(id).unwrap().pos;
        for light in &l.lights {
            let gap = (light.pos - at).len();
            assert!(
                gap > light.radius,
                "{id} lies {gap} m from light {}",
                light.id.0
            );
        }
    }
}

#[test]
fn people_and_animals() {
    let roles = |id| {
        real_layout(id)
            .guards
            .iter()
            .map(|g| (g.name, g.role))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        roles(MissionId::Mansion),
        vec![
            ("Gustav", GuardRole::Sentry),
            ("Henrike", GuardRole::Patrol),
            ("Konrad", GuardRole::Patrol),
            ("Bruno", GuardRole::Patrol),
            ("Ottilie", GuardRole::Servant),
            ("Albrecht Fuchs", GuardRole::Sleeper),
        ]
    );
    assert_eq!(
        roles(MissionId::Warehouse),
        vec![
            ("Ewald", GuardRole::Sleeper),
            ("Sigrun", GuardRole::Patrol),
            ("Lorenz", GuardRole::Patrol),
            ("Matthias", GuardRole::Sentry),
            ("Pieter", GuardRole::Servant),
        ]
    );
    let animals = |id| {
        real_layout(id)
            .animals
            .iter()
            .map(|a| (a.name, a.kind))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        animals(MissionId::Mansion),
        vec![("Duchess", AnimalKind::Cat), ("Brutus", AnimalKind::Dog)]
    );
    assert_eq!(
        animals(MissionId::Warehouse),
        vec![("Anchor", AnimalKind::Dog)]
    );
}

#[test]
fn every_animal_has_a_stable_id_unique_in_its_level() {
    let ids = |id| {
        super::animals(id)
            .iter()
            .map(|a| (a.id, a.name))
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(MissionId::Tutorial), vec![(AnimalId(1), "Grimalkin")]);
    assert_eq!(
        ids(MissionId::Mansion),
        vec![(AnimalId(1), "Duchess"), (AnimalId(2), "Brutus")]
    );
    assert_eq!(ids(MissionId::Warehouse), vec![(AnimalId(1), "Anchor")]);
    for mission in MissionId::ALL {
        let all = ids(mission);
        let unique: std::collections::BTreeSet<AnimalId> = all.iter().map(|(id, _)| *id).collect();
        assert_eq!(unique.len(), all.len(), "{mission:?}: {all:?}");
    }
}

#[test]
fn every_level_has_its_animals_and_each_dog_level_one_piece_of_meat() {
    let names = |id| {
        super::animals(id)
            .iter()
            .map(|a| (a.name, a.kind))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(MissionId::Tutorial),
        vec![("Grimalkin", AnimalKind::Cat)]
    );
    assert_eq!(super::animals(MissionId::Tutorial), vec![super::YARD_CAT]);
    assert_eq!(super::YARD_CAT.pos, p(14.75, 0.0, 9.25));
    assert_eq!(
        names(MissionId::Mansion),
        vec![("Duchess", AnimalKind::Cat), ("Brutus", AnimalKind::Dog)]
    );
    assert_eq!(
        names(MissionId::Warehouse),
        vec![("Anchor", AnimalKind::Dog)]
    );
    // Brutus guards the garden, well away from the walnut-tree route.
    let mansion = real_layout(MissionId::Mansion);
    let brutus = mansion.animals[1].pos;
    assert!(
        mansion
            .piece("garden")
            .unwrap()
            .covers_xz(brutus.x, brutus.z)
    );
    let bait = |l: &Layout| {
        l.items_with(ItemRole::Bait)
            .map(|i| (i.id, i.value))
            .collect::<Vec<_>>()
    };
    assert_eq!(bait(&mansion), vec![("ham_hock", 0)]);
    assert_eq!(
        mansion.item("ham_hock").unwrap().pos,
        p(-14.6, 0.45, -14.75)
    );
    // No item of a mission lies on top of another one.
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let l = real_layout(id);
        for (i, a) in l.items.iter().enumerate() {
            for b in &l.items[i + 1..] {
                let gap = (a.pos - b.pos).len();
                assert!(gap >= 0.3, "{} and {} are {gap} m apart", a.id, b.id);
            }
        }
    }
    assert_eq!(
        bait(&real_layout(MissionId::Warehouse)),
        vec![("salt_beef", 0)]
    );
}

#[test]
fn lights_have_ids_and_radii() {
    let m = real_layout(MissionId::Mansion);
    assert_eq!(m.lights.len(), 13);
    let hearth = m.lights.iter().find(|l| l.id.0 == 5).unwrap();
    assert!(
        (hearth.radius - 6.0).abs() < 1e-6,
        "the hearth is banked low"
    );
    let w = real_layout(MissionId::Warehouse);
    assert_eq!(w.lights.len(), 8);
    let brazier = w.lights.iter().find(|l| l.id.0 == 4).unwrap();
    assert!((brazier.radius - 9.0).abs() < 1e-6);
}

#[test]
fn no_mission_light_sits_inside_a_blocking_piece() {
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let l = real_layout(id);
        for light in &l.lights {
            let solid = l
                .pieces
                .iter()
                .find(|b| b.kind.blocks() && b.contains(light.pos))
                .map(|b| b.id);
            assert_eq!(solid, None, "{id}: light {}", light.id.0);
        }
    }
}

/// Route id, expected keys in pickup order, expected loot in reach.
type Expect = (&'static str, &'static [&'static str], u32);

fn check_routes(id: MissionId, expected: &[Expect]) {
    let l = real_layout(id);
    let grid = NavGrid::new(&l);
    let ids: Vec<&str> = l.routes.iter().map(|r| r.id).collect();
    let expected_ids: Vec<&str> = expected.iter().map(|e| e.0).collect();
    assert_eq!(ids, expected_ids, "{id}");
    for &(route_id, keys, loot) in expected {
        let report = check_route(&l, &grid, l.route(route_id).unwrap());
        assert!(report.target, "{route_id}: target reachable");
        assert!(report.extraction, "{route_id}: extraction from target");
        assert_eq!(report.keys, keys, "{route_id}");
        assert_eq!(report.loot, loot, "{route_id}");
        assert!(
            report.loot >= mission_def(id).loot_target,
            "{route_id}: loot target can be met"
        );
    }
    assert!(l.routes.iter().any(|r| r.no_kill), "{id}: no-kill route");
    assert!(
        l.routes.iter().any(|r| r.no_knockout),
        "{id}: no-knockout route"
    );
}

#[test]
fn mansion_routes_reach_the_box_and_the_cart() {
    check_routes(
        MissionId::Mansion,
        &[
            ("garden_tree", &[], 320),
            ("service_kitchen", &["service_gate_key", "study_key"], 595),
            ("front_gate", &["study_key"], 635),
        ],
    );
}

#[test]
fn warehouse_routes_reach_the_seal_and_the_boat() {
    check_routes(
        MissionId::Warehouse,
        &[
            ("roof_skylight", &[], 330),
            ("loading_door", &["loading_door_key", "office_key"], 550),
        ],
    );
}

#[test]
fn routes_need_their_own_links() {
    // Without any link, the front of the mansion is a closed box.
    let l = real_layout(MissionId::Mansion);
    let grid = NavGrid::new(&l);
    let mut walled_in = l.route("garden_tree").unwrap().clone();
    walled_in.links.clear();
    let report = check_route(&l, &grid, &walled_in);
    assert!(!report.target);
    assert!(!report.extraction);
    // The skylight route without the skylight never reaches the office.
    let w = real_layout(MissionId::Warehouse);
    let wgrid = NavGrid::new(&w);
    let mut no_skylight = w.route("roof_skylight").unwrap().clone();
    no_skylight.links.retain(|&id| id != "skylight");
    assert!(!check_route(&w, &wgrid, &no_skylight).target);
    // The loading door route without the office key stops at the door.
    let mut no_office_key = w.route("loading_door").unwrap().clone();
    no_office_key.keys.retain(|&k| k != "office_key");
    let report = check_route(&w, &wgrid, &no_office_key);
    assert!(!report.target);
    assert_eq!(report.keys, ["loading_door_key"]);
}

#[test]
fn layouts_use_every_kind_of_piece_they_document() {
    let kinds = |id| {
        let l = real_layout(id);
        [
            l.pieces.iter().any(|p| matches!(p.kind, PieceKind::Tree)),
            l.pieces
                .iter()
                .any(|p| matches!(p.kind, PieceKind::Climbable)),
            l.pieces.iter().any(|p| matches!(p.kind, PieceKind::Window)),
            l.pieces.iter().any(|p| matches!(p.kind, PieceKind::Hatch)),
            l.pieces.iter().any(|p| matches!(p.kind, PieceKind::Stair)),
        ]
    };
    assert_eq!(kinds(MissionId::Mansion), [true, true, true, true, true]);
    assert_eq!(
        kinds(MissionId::Warehouse),
        [false, true, false, true, true]
    );
}

#[test]
fn full_run_pays_loot_bonus_and_letters() {
    // Mansion, walnut-tree route: every crown in reach, plus the letters.
    let mut s = new_mission_state(MissionId::Mansion);
    s.complete("silver_reliquary");
    s.complete("love_letters");
    s.complete("escape");
    s.add_loot(320);
    assert_eq!(outcome(&s), Outcome::Success);
    assert_eq!(
        mission_reward(&s),
        320 + OPTIONAL_OBJECTIVE_BONUS + SUCCESS_BONUS
    );
}

#[test]
fn floors_are_thin_and_slabs_hold_a_ceiling() {
    let m = real_layout(MissionId::Mansion);
    let street = m.piece("street").unwrap();
    assert_eq!(street.min, layout::p(-26.0, -0.2, 22.0));
    assert_eq!(street.max, layout::p(26.0, 0.0, 30.0));
    let cellar = m.piece("cellar").unwrap();
    assert_eq!(cellar.min, layout::p(-11.5, -3.2, -7.5));
    let study = m.piece("study").unwrap();
    assert_eq!(study.min, layout::p(3.5, 3.0, -7.5));
    assert_eq!(study.max, layout::p(11.5, 3.5, 0.0));
    let w = real_layout(MissionId::Warehouse);
    let roof = w.piece("roof").unwrap();
    assert_eq!(roof.min, layout::p(-12.0, 7.5, -12.0));
    assert_eq!(roof.max, layout::p(12.0, 8.0, 8.0));
}

#[test]
fn spawns_and_extractions() {
    let m = real_layout(MissionId::Mansion);
    assert_eq!(m.spawn, layout::p(-17.75, 0.0, 26.25));
    assert_eq!(
        m.extraction,
        layout::aabb([-26.0, -0.5, 24.0], [-23.0, 2.0, 30.0])
    );
    let w = real_layout(MissionId::Warehouse);
    assert_eq!(w.spawn, layout::p(17.75, 0.0, 20.75));
    assert_eq!(
        w.extraction,
        layout::aabb([-20.0, -0.5, 19.0], [-17.0, 2.0, 22.0])
    );
    assert!(w.spawn_yaw.abs() < 1e-6);
}

#[test]
fn the_yard_starts_with_the_blackjack_and_the_sword_only() {
    // WISH-056: the practice yard teaches the bow, so the bow lies there.
    let kit = starting_inventory(MissionId::Tutorial);
    let mut expected = Inventory::new();
    expected.blackjack = true;
    expected.sword = true;
    assert_eq!(kit, expected);
    assert!(!kit.bow);
    assert_eq!(kit.arrows, [0; 5]);
}

#[test]
fn every_job_after_the_yard_starts_with_the_bow_and_a_full_quiver() {
    use crate::inventory::ArrowKind;
    for id in [MissionId::Mansion, MissionId::Warehouse] {
        let kit = starting_inventory(id);
        assert!(kit.bow, "{id}: bow");
        assert!(kit.blackjack, "{id}: blackjack");
        assert!(kit.sword, "{id}: sword");
        let arrows = |k: ArrowKind| kit.arrows[k.index()];
        assert_eq!(arrows(ArrowKind::Broadhead), 20, "{id}");
        assert_eq!(arrows(ArrowKind::Water), 20, "{id}");
        assert_eq!(arrows(ArrowKind::Blunt), 20, "{id}");
        assert_eq!(arrows(ArrowKind::Fire), 0, "{id}");
        assert_eq!(arrows(ArrowKind::Poison), 0, "{id}");
        assert_eq!(kit.food, [0; 4], "{id}: no food");
        assert_eq!(kit.meat, 0, "{id}: no meat");
        assert_eq!(kit.loot, Vec::new(), "{id}: no loot");
        assert_eq!(kit.keys, Vec::new(), "{id}: no keys");
        assert_eq!(
            kit.quest_items,
            Vec::<String>::new(),
            "{id}: no mission items"
        );
        assert_eq!(kit.selected, None, "{id}: nothing in hand");
        assert_eq!(kit.arrow_kind, ArrowKind::Broadhead, "{id}");
    }
}

#[test]
fn bow_only_kits_hold_enough_broadheads() {
    // Each job that starts with the bow can drop every guard of its level
    // with body hits alone (combat design, section 8; plan v0.10.0, risks).
    use crate::ai::{BODY_ARROW_POINTS, LETHAL_POINTS};
    use crate::inventory::ArrowKind;
    let hits = usize::from(LETHAL_POINTS.div_ceil(BODY_ARROW_POINTS));
    assert_eq!(hits, 3);
    let mut jobs = Vec::new();
    for id in MissionId::ALL {
        let kit = starting_inventory(id);
        if !kit.bow {
            continue;
        }
        let guards = real_layout(id).guards.len();
        let broadheads = kit.arrows[ArrowKind::Broadhead.index()] as usize;
        assert!(
            guards * hits <= broadheads,
            "{id}: {guards} guards, {broadheads} broadheads"
        );
        jobs.push((id, guards));
    }
    assert_eq!(
        jobs,
        [(MissionId::Mansion, 6), (MissionId::Warehouse, 5)],
        "the jobs with a bow"
    );
}

#[test]
fn every_starting_kit_stays_within_the_stack_limits() {
    use crate::inventory::{ARROW_STACK_LIMIT, FOOD_STACK_LIMIT, MEAT_STACK_LIMIT};
    for id in MissionId::ALL {
        let kit = starting_inventory(id);
        assert!(kit.arrows.iter().all(|&n| n <= ARROW_STACK_LIMIT), "{id}");
        assert!(kit.food.iter().all(|&n| n <= FOOD_STACK_LIMIT), "{id}");
        assert!(kit.meat <= MEAT_STACK_LIMIT, "{id}");
    }
}
