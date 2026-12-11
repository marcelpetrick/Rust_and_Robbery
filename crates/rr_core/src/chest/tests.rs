// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::inventory::{FOOD_STACK_LIMIT, FoodKind};

const AT: V3 = V3::new(1.0, 0.5, -2.0);

fn loot(name: &str, value: u32) -> ItemKind {
    ItemKind::Loot {
        name: name.to_owned(),
        value,
    }
}

fn bread() -> ItemKind {
    ItemKind::Food(FoodKind::Bread)
}

fn shed_chest() -> Chest {
    Chest::new(
        "shed_chest",
        vec![bread(), loot("Ein paar Münzen 🪙", 12)],
        CREAK_LOUDNESS,
    )
}

fn no_key(_: &KeyId) -> bool {
    false
}

fn any_key(_: &KeyId) -> bool {
    true
}

/// Presses, then holds (or not) for `seconds` in steps of 0.05 s and
/// returns every event.
fn run(chest: &mut Chest, held: bool, seconds: f32, stance: Stance) -> Vec<ChestEvent> {
    let steps = (seconds / 0.05).round() as usize;
    (0..steps)
        .filter_map(|_| chest.tick(0.05, held, stance, AT))
        .collect()
}

fn open(chest: &mut Chest) {
    chest.press(&any_key, &mut Inventory::new());
    run(chest, false, 1.0, Stance::Standing);
    assert_eq!(chest.state, ChestState::Open);
}

#[test]
fn styles_and_lid_positions() {
    assert!((OpenStyle::Fast.seconds() - 0.8).abs() < 1e-6);
    assert!((OpenStyle::Slow.seconds() - 2.0).abs() < 1e-6);
    let key = KeyId("k".to_owned());
    assert!(ChestState::Locked { key }.lid().abs() < 1e-6);
    assert!(ChestState::Closed.lid().abs() < 1e-6);
    let half = ChestState::Opening {
        progress: 0.4,
        style: Some(OpenStyle::Slow),
    };
    assert!((half.lid() - 0.4).abs() < 1e-6);
    assert!((ChestState::Open.lid() - 1.0).abs() < 1e-6);
}

#[test]
fn a_new_chest_is_closed_and_a_locked_one_names_its_key() {
    let c = shed_chest();
    assert_eq!(c.id, "shed_chest");
    assert_eq!(c.state, ChestState::Closed);
    assert!(!c.picked);
    assert!((c.creak - 1.0).abs() < 1e-6);
    let l = shed_chest().locked("strongbox_key 🔑");
    assert_eq!(
        l.state,
        ChestState::Locked {
            key: KeyId("strongbox_key 🔑".to_owned())
        }
    );
}

#[test]
fn a_tap_opens_fast_and_loud() {
    let mut c = shed_chest();
    assert_eq!(c.press(&no_key, &mut Inventory::new()), Press::Started);
    assert_eq!(
        c.state,
        ChestState::Opening {
            progress: 0.0,
            style: None
        }
    );
    // Let go at once: the lid is yanked and creaks.
    let first = c.tick(0.05, false, Stance::Standing, AT);
    assert_eq!(
        first,
        Some(ChestEvent::Yanked(NoiseEvent {
            pos: AT,
            loudness: 1.0,
            kind: NoiseKind::ChestLid,
        }))
    );
    // The rest of the fast swing: 0.8 s, then open.
    let mut frames = 0;
    let mut last = None;
    while c.state != ChestState::Open {
        last = c.tick(0.05, false, Stance::Standing, AT);
        frames += 1;
    }
    assert_eq!(last, Some(ChestEvent::Opened));
    assert_eq!(frames, 16, "0.8 s in 0.05 s steps");
    // An open lid does not move any more.
    assert_eq!(c.tick(0.05, true, Stance::Standing, AT), None);
}

#[test]
fn a_crouched_tap_is_half_as_loud() {
    let mut c = shed_chest();
    c.press(&no_key, &mut Inventory::new());
    let Some(ChestEvent::Yanked(noise)) = c.tick(0.05, false, Stance::Crouched, AT) else {
        panic!("a tap yanks the lid");
    };
    assert!((noise.loudness - 0.5).abs() < 1e-6);
    assert!((creak_loudness(1.4, Stance::Standing) - 1.4).abs() < 1e-6);
    assert!((creak_loudness(1.4, Stance::Crouched) - 0.7).abs() < 1e-6);
}

#[test]
fn holding_opens_slowly_and_silently() {
    let mut c = shed_chest();
    c.press(&no_key, &mut Inventory::new());
    // Held under the threshold: the lid creeps, nothing is decided yet.
    for _ in 0..4 {
        assert_eq!(c.tick(0.05, true, Stance::Standing, AT), None);
    }
    let ChestState::Opening { progress, style } = c.state.clone() else {
        panic!("still opening");
    };
    assert!((progress - 0.1).abs() < 1e-5, "0.2 s of 2 s");
    assert_eq!(style, None);
    // Reaching the threshold chooses the slow way.
    assert_eq!(
        c.tick(0.05, true, Stance::Standing, AT),
        Some(ChestEvent::Eased)
    );
    // From now on letting go changes nothing: no creak ever comes.
    let events = run(&mut c, false, 1.8, Stance::Standing);
    assert_eq!(events, vec![ChestEvent::Opened]);
    assert_eq!(c.state, ChestState::Open);
}

#[test]
fn the_slow_swing_takes_two_seconds() {
    let mut c = shed_chest();
    c.press(&no_key, &mut Inventory::new());
    let events = run(&mut c, true, 1.9, Stance::Standing);
    assert_eq!(events, vec![ChestEvent::Eased]);
    assert!(matches!(c.state, ChestState::Opening { .. }));
    assert_eq!(
        run(&mut c, true, 0.15, Stance::Standing),
        vec![ChestEvent::Opened]
    );
}

#[test]
fn closed_and_locked_chests_do_not_tick() {
    let mut c = shed_chest();
    assert_eq!(c.tick(0.1, false, Stance::Standing, AT), None);
    assert_eq!(c.state, ChestState::Closed);
    let mut l = shed_chest().locked("k");
    assert_eq!(l.tick(0.1, true, Stance::Standing, AT), None);
}

#[test]
fn a_locked_chest_needs_its_key() {
    let mut c = shed_chest().locked("strongbox_key");
    let mut inv = Inventory::new();
    assert_eq!(c.press(&no_key, &mut inv), Press::Refused);
    assert!(matches!(c.state, ChestState::Locked { .. }));
    // Only the right key turns.
    let wrong = |k: &KeyId| k.0 == "study_key";
    assert_eq!(c.press(&wrong, &mut inv), Press::Refused);
    let right = |k: &KeyId| k.0 == "strongbox_key";
    assert_eq!(c.press(&right, &mut inv), Press::Unlocked);
    assert_eq!(
        c.state,
        ChestState::Opening {
            progress: 0.0,
            style: None
        }
    );
    assert_eq!(c.press(&right, &mut inv), Press::Busy);
}

#[test]
fn first_press_takes_the_top_item_and_the_second_takes_the_rest() {
    let mut c = Chest::new(
        "linen",
        vec![loot("Nachtmütze", 15), loot("Lavendel 💜", 5), bread()],
        0.8,
    );
    open(&mut c);
    let mut inv = Inventory::new();
    assert_eq!(
        c.press(&no_key, &mut inv),
        Press::Took(Taken {
            items: vec![loot("Nachtmütze", 15)],
            refused: Vec::new(),
        })
    );
    assert!(c.picked);
    assert_eq!(c.contents.len(), 2);
    assert_eq!(
        c.press(&no_key, &mut inv),
        Press::Took(Taken {
            items: vec![loot("Lavendel 💜", 5), bread()],
            refused: Vec::new(),
        })
    );
    assert_eq!(c.contents, Vec::<ItemKind>::new());
    assert_eq!(inv.loot_total(), 20);
    assert_eq!(inv.count(&bread()), 1);
    assert_eq!(c.press(&no_key, &mut inv), Press::Empty);
}

#[test]
fn an_empty_chest_says_so() {
    let mut c = Chest::new("bare", Vec::new(), 1.0);
    open(&mut c);
    assert_eq!(c.press(&no_key, &mut Inventory::new()), Press::Empty);
    assert_eq!(EMPTY_LINE, "Someone got here first. Possibly you.");
    assert!(LOCKED_LINE.contains("key"));
    assert!(UNLOCKED_LINE.contains("key turns"));
}

#[test]
fn food_that_does_not_fit_stays_in_the_chest() {
    let mut full = Inventory::new();
    for _ in 0..FOOD_STACK_LIMIT {
        full.add(bread()).unwrap();
    }
    let mut c = shed_chest();
    open(&mut c);
    let refusal = InventoryError::StackFull {
        item: bread(),
        limit: FOOD_STACK_LIMIT,
    };
    // First press: the bread is the top item and does not fit.
    assert_eq!(
        c.press(&no_key, &mut full),
        Press::Took(Taken {
            items: Vec::new(),
            refused: vec![refusal.clone()],
        })
    );
    assert_eq!(c.contents, vec![bread(), loot("Ein paar Münzen 🪙", 12)]);
    // Second press: the coins come, the bread stays.
    assert_eq!(
        c.press(&no_key, &mut full),
        Press::Took(Taken {
            items: vec![loot("Ein paar Münzen 🪙", 12)],
            refused: vec![refusal],
        })
    );
    assert_eq!(c.contents, vec![bread()]);
}

#[test]
fn single_items_can_be_taken_by_index() {
    let mut c = shed_chest();
    let mut inv = Inventory::new();
    assert_eq!(c.take(0, &mut inv), Err(TakeError::NotOpen));
    open(&mut c);
    assert_eq!(c.take(5, &mut inv), Err(TakeError::NoSuchItem(5)));
    assert!(!c.picked);
    assert_eq!(c.take(1, &mut inv), Ok(loot("Ein paar Münzen 🪙", 12)));
    assert!(c.picked, "after one item the next press takes all");
    assert_eq!(c.contents, vec![bread()]);
    let mut full = Inventory::new();
    for _ in 0..FOOD_STACK_LIMIT {
        full.add(bread()).unwrap();
    }
    let refused = c.take(0, &mut full);
    assert_eq!(
        refused,
        Err(TakeError::Refused(InventoryError::StackFull {
            item: bread(),
            limit: FOOD_STACK_LIMIT
        }))
    );
    assert_eq!(c.contents, vec![bread()]);
    assert_eq!(c.take(0, &mut inv), Ok(bread()));
    assert_eq!(c.contents, Vec::<ItemKind>::new());
}

#[test]
fn take_errors_read_well() {
    assert_eq!(
        TakeError::NoSuchItem(3).to_string(),
        "there is no item 3 in the chest"
    );
    assert_eq!(TakeError::NotOpen.to_string(), "the chest is not open");
    let full = TakeError::Refused(InventoryError::StackFull {
        item: bread(),
        limit: 5,
    });
    assert_eq!(full.to_string(), "no room: you cannot carry more than 5");
}

#[test]
fn opening_again_forgets_earlier_picking() {
    let mut c = shed_chest();
    c.picked = true;
    open(&mut c);
    assert!(!c.picked, "a freshly opened lid starts with the top item");
}

#[test]
fn chests_survive_json() {
    let mut c = shed_chest().locked("schlüssel 🗝");
    let json = serde_json::to_string(&c).unwrap();
    assert_eq!(serde_json::from_str::<Chest>(&json).unwrap(), c);
    c.state = ChestState::Opening {
        progress: 0.25,
        style: Some(OpenStyle::Slow),
    };
    let json = serde_json::to_string(&c).unwrap();
    assert_eq!(serde_json::from_str::<Chest>(&json).unwrap(), c);
}
