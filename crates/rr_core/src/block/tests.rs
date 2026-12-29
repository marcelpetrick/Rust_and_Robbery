// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the block and the stamina of sword fighting.

use super::*;
use crate::health::InjuryLevel;

/// Ten milliseconds, the step of these tests.
const STEP: Micros = 10_000;

fn press(stamina: f32) -> BlockInput {
    BlockInput {
        button: Button::Pressed,
        sword: true,
        blow: false,
        stamina,
        ready_for: STEP,
    }
}

fn raised(age: Micros) -> Block {
    Block {
        raised: true,
        age,
        ..Block::default()
    }
}

fn with_stamina(stamina: f32) -> Health {
    Health {
        stamina,
        ..Health::default()
    }
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-5, "{a} != {b}");
}

#[test]
fn the_lines_of_the_sword_and_the_block() {
    assert_eq!(ARM_SAYS_NO, "Your arm says no.");
    assert_eq!(ARM_COMPLAINS, "Your arm files a complaint.");
    assert_eq!(NO_PARRY, "A blackjack parries nothing. It knows its place.");
}

#[test]
fn cancel_blocks_with_the_sword_and_still_eases_the_bow() {
    assert_eq!(cancel_use(Some(Equip::Sword)), CancelUse::Block);
    assert_eq!(cancel_use(Some(Equip::Bow)), CancelUse::EaseBow);
    assert_eq!(cancel_use(Some(Equip::Blackjack)), CancelUse::NoParry);
    assert_eq!(cancel_use(None), CancelUse::Nothing);
}

#[test]
fn a_block_cannot_be_raised_below_a_quarter_stamina() {
    let low = step_block(Block::default(), &press(0.249_99), STEP);
    assert_eq!(low.block, Block::default());
    assert!(low.refused, "the press is refused with a line");
    let still_held = BlockInput {
        button: Button::Held,
        ..press(0.249_99)
    };
    let quiet = step_block(Block::default(), &still_held, STEP);
    assert_eq!((quiet.block, quiet.refused), (Block::default(), false));
    // Held on, it rises once the bar reaches a quarter.
    let up = step_block(Block::default(), &still_held_at(0.25), STEP);
    assert_eq!((up.block, up.refused), (raised(STEP), false));
}

fn still_held_at(stamina: f32) -> BlockInput {
    BlockInput {
        button: Button::Held,
        ..press(stamina)
    }
}

#[test]
fn a_raised_block_is_as_old_as_its_press_and_ages_while_held() {
    let early = BlockInput {
        ready_for: 4_000,
        ..press(1.0)
    };
    assert_eq!(
        step_block(Block::default(), &early, STEP).block,
        raised(4_000)
    );
    // A press older than the step counts from the step's start.
    let old = BlockInput {
        ready_for: 25_000,
        ..press(1.0)
    };
    assert_eq!(step_block(Block::default(), &old, STEP).block, raised(STEP));
    let on = step_block(raised(4_000), &still_held_at(1.0), STEP);
    assert_eq!((on.block, on.refused), (raised(14_000), false));
    // A raised block stays up with little stamina; it breaks at contact.
    assert_eq!(
        step_block(raised(0), &still_held_at(0.0), STEP).block,
        raised(STEP)
    );
}

#[test]
fn letting_go_or_putting_the_sword_away_lowers_the_block() {
    let let_go = BlockInput {
        button: Button::Up,
        ..press(1.0)
    };
    assert_eq!(
        step_block(raised(80_000), &let_go, STEP).block,
        Block::default()
    );
    let bow = BlockInput {
        sword: false,
        ..press(1.0)
    };
    assert_eq!(
        step_block(raised(80_000), &bow, STEP).block,
        Block::default()
    );
    let empty = step_block(Block::default(), &bow, STEP);
    assert_eq!((empty.block, empty.refused), (Block::default(), false));
}

#[test]
fn a_block_pressed_during_a_blow_rises_when_it_ends() {
    let during = BlockInput {
        blow: true,
        ..press(1.0)
    };
    let wait = step_block(Block::default(), &during, STEP);
    assert_eq!((wait.block, wait.refused), (Block::default(), false));
    // The blow ended 3 ms before the end of the next step: it rises then.
    let after = BlockInput {
        button: Button::Held,
        ready_for: 3_000,
        ..press(1.0)
    };
    assert_eq!(step_block(wait.block, &after, STEP).block, raised(3_000));
}

#[test]
fn a_broken_block_stays_down_until_pressed_again() {
    let broken = Block {
        broken: true,
        ..Block::default()
    };
    // Held on (also across a load): it stays down, with enough stamina.
    let kept = step_block(broken, &still_held_at(1.0), STEP);
    assert_eq!((kept.block, kept.refused), (broken, false));
    let let_go = BlockInput {
        button: Button::Up,
        ..press(1.0)
    };
    // A fresh press lifts the latch and raises the block at once, even
    // when the release fell inside the same step.
    assert_eq!(step_block(broken, &press(1.0), STEP).block, raised(STEP));
    let free = step_block(broken, &let_go, STEP).block;
    assert_eq!(free, Block::default());
    assert_eq!(step_block(free, &press(1.0), STEP).block, raised(STEP));
    // Putting the sword away while held does not lift the latch.
    let away = BlockInput {
        sword: false,
        ..still_held_at(1.0)
    };
    assert_eq!(step_block(broken, &away, STEP).block, broken);
}

#[test]
fn the_time_without_regeneration_runs_down() {
    let resting = Block {
        no_regen: 25_000,
        ..Block::default()
    };
    let idle = BlockInput::default();
    let one = step_block(resting, &idle, STEP).block;
    assert_eq!(one.no_regen, 15_000);
    let two = step_block(one, &idle, STEP).block;
    assert_eq!(two.no_regen, 5_000);
    assert_eq!(step_block(two, &idle, STEP).block.no_regen, 0);
    // It runs while the block is up too.
    let up = Block {
        no_regen: 25_000,
        ..raised(0)
    };
    assert_eq!(
        step_block(up, &still_held_at(1.0), STEP).block.no_regen,
        15_000
    );
}

#[test]
fn a_held_block_regains_no_stamina() {
    let mut h = with_stamina(0.5);
    tick_stamina(&mut h, &raised(0), false, 1_000_000);
    close(h.stamina, 0.45);
    let mut empty = with_stamina(0.01);
    tick_stamina(&mut empty, &raised(0), false, 1_000_000);
    assert_eq!(empty.stamina, 0.0);
    // Down, but inside the time without regeneration: nothing comes back.
    let waiting = Block {
        no_regen: 1,
        ..Block::default()
    };
    let mut w = with_stamina(0.5);
    tick_stamina(&mut w, &waiting, false, 1_000_000);
    assert_eq!(w.stamina, 0.5);
    // Down and free: a quarter of the cap per second.
    let mut free = with_stamina(0.5);
    tick_stamina(&mut free, &Block::default(), false, 1_000_000);
    close(free.stamina, 0.75);
    let mut hurt = Health {
        injury: InjuryLevel::Wounded,
        stamina: 0.0,
        ..Health::default()
    };
    tick_stamina(&mut hurt, &Block::default(), false, 1_000_000);
    close(hurt.stamina, 0.175);
}

#[test]
fn a_sword_blow_costs_stamina_that_does_not_return_mid_blow() {
    let mut full = with_stamina(1.0);
    assert_eq!(try_sword_blow(&mut full, &Block::default()), BlowStart::Go);
    close(full.stamina, 0.85);
    tick_stamina(&mut full, &Block::default(), true, 500_000);
    close(full.stamina, 0.85);
    let mut last = with_stamina(0.15);
    assert_eq!(try_sword_blow(&mut last, &Block::default()), BlowStart::Go);
    assert_eq!(last.stamina, 0.0);
    let mut tired = with_stamina(0.149_99);
    assert_eq!(
        try_sword_blow(&mut tired, &Block::default()),
        BlowStart::Tired
    );
    assert_eq!(tired.stamina, 0.149_99);
    let mut blocking = with_stamina(1.0);
    assert_eq!(
        try_sword_blow(&mut blocking, &raised(0)),
        BlowStart::Blocking
    );
    assert_eq!(blocking.stamina, 1.0);
}

#[test]
fn a_blocking_player_walks_at_half_speed() {
    assert_eq!(walk_factor(&raised(0)), 0.5);
    assert_eq!(walk_factor(&Block::default()), 1.0);
}

fn at_degrees(deg: f32) -> V3 {
    let r = deg.to_radians();
    V3::new(r.sin(), 0.7, -r.cos())
}

#[test]
fn a_block_does_not_stop_a_blow_from_the_side() {
    let view = V3::new(0.0, -0.3, -1.0);
    assert!(in_block_arc(view, at_degrees(0.0)));
    assert!(in_block_arc(view, at_degrees(59.9)));
    assert!(in_block_arc(view, at_degrees(-59.9)));
    assert!(!in_block_arc(view, at_degrees(60.1)));
    assert!(!in_block_arc(view, at_degrees(-60.1)));
    assert!(!in_block_arc(view, at_degrees(180.0)));
    // A guard right above or below the player has no side: not in front.
    assert!(!in_block_arc(view, V3::new(0.0, 1.0, 0.0)));
    let up = raised(700_000);
    assert_eq!(judge_contact(&up, 100_000, false, 1.0), Guarded::Hit);
    assert_eq!(judge_contact(&up, 100_000, true, 1.0), Guarded::Blocked);
}

#[test]
fn a_block_counts_only_when_raised_before_the_strike_began() {
    // 150 ms into the strike, at contact.
    let strike = 150_000;
    assert_eq!(
        judge_contact(&raised(150_001), strike, true, 1.0),
        Guarded::Blocked
    );
    assert_eq!(
        judge_contact(&raised(150_000), strike, true, 1.0),
        Guarded::Hit
    );
    assert_eq!(
        judge_contact(&raised(149_999), strike, true, 1.0),
        Guarded::Hit
    );
    let down = Block {
        age: 900_000,
        ..Block::default()
    };
    assert_eq!(judge_contact(&down, strike, true, 1.0), Guarded::Hit);
    // The stamina at contact decides between a block and a broken one.
    assert_eq!(
        judge_contact(&raised(600_000), strike, true, 0.25),
        Guarded::Blocked
    );
    assert_eq!(
        judge_contact(&raised(600_000), strike, true, 0.249_99),
        Guarded::Broken
    );
}

#[test]
fn a_block_costs_a_quarter_of_the_stamina() {
    let mut block = raised(600_000);
    let mut h = with_stamina(1.0);
    assert_eq!(
        take_contact(Guarded::Blocked, &mut block, &mut h, 50.0),
        0.0
    );
    assert_eq!(h.stamina, 0.75);
    assert_eq!(h.hp, 100.0);
    assert_eq!(
        block,
        Block {
            no_regen: BLOCK_NO_REGEN,
            ..raised(600_000)
        }
    );
}

#[test]
fn a_broken_block_lets_half_the_blow_through() {
    let mut block = raised(600_000);
    let mut h = with_stamina(0.2);
    assert_eq!(
        take_contact(Guarded::Broken, &mut block, &mut h, 50.0),
        25.0
    );
    assert_eq!(h.stamina, 0.0);
    assert_eq!(
        block,
        Block {
            raised: false,
            age: 0,
            broken: true,
            no_regen: BLOCK_NO_REGEN,
        }
    );
    assert_eq!(
        take_contact(Guarded::Broken, &mut raised(0), &mut h, 34.0),
        17.0
    );
}

#[test]
fn an_unblocked_blow_lands_whole_and_changes_no_block() {
    let mut block = Block {
        no_regen: 7,
        ..Block::default()
    };
    let before = block;
    let mut h = with_stamina(0.6);
    assert_eq!(take_contact(Guarded::Hit, &mut block, &mut h, 50.0), 50.0);
    assert_eq!((block, h.stamina), (before, 0.6));
}

#[test]
fn the_sword_shakes_only_while_a_caught_blow_keeps_stamina_away() {
    assert_eq!(since_caught(&Block::default()), None);
    let fresh = Block {
        no_regen: BLOCK_NO_REGEN,
        ..raised(0)
    };
    assert_eq!(since_caught(&fresh), Some(0));
    let later = Block {
        no_regen: 1_000_000,
        ..raised(0)
    };
    assert_eq!(since_caught(&later), Some(500_000));
    let odd = Block {
        no_regen: BLOCK_NO_REGEN + 1,
        ..raised(0)
    };
    assert_eq!(since_caught(&odd), Some(0));
}

/// One sword guard against a player who raises the block `lead` before
/// each contact and lets it go at the contact (design 12; a lead of
/// `None`: held all along). Contacts every 2.15 s from 1.35 s, each 150
/// ms into the strike. Returns how the first `count` blows met the player.
fn duel(lead: Option<Micros>, count: usize) -> Vec<Guarded> {
    let contact = |k: usize| 1_350_000 + 2_150_000 * u32::try_from(k).unwrap();
    let mut block = Block::default();
    let mut health = Health::default();
    let mut out = Vec::new();
    let mut was_held = false;
    let mut t: Micros = 0;
    while out.len() < count {
        let next = contact(out.len());
        let held = lead.is_none_or(|lead| t >= next - lead);
        let button = match (held, was_held) {
            (false, _) => Button::Up,
            (true, false) => Button::Pressed,
            (true, true) => Button::Held,
        };
        let input = BlockInput {
            button,
            sword: true,
            blow: false,
            stamina: health.stamina,
            ready_for: STEP,
        };
        was_held = held;
        t += STEP;
        block = step_block(block, &input, STEP).block;
        tick_stamina(&mut health, &block, false, STEP);
        if t == next {
            let guarded = judge_contact(&block, 150_000, true, health.stamina);
            let damage = take_contact(guarded, &mut block, &mut health, 50.0);
            health.damage(damage, crate::health::DamageCause::Blade);
            out.push(guarded);
            if lead.is_some() {
                was_held = false;
                block = step_block(block, &BlockInput::default(), 0).block;
            }
        }
    }
    out
}

#[test]
fn timed_blocks_against_one_guard_run_out() {
    use Guarded::{Blocked, Broken, Hit};
    // Design 7 and 12: held all along, two blocks hold and the third breaks.
    assert_eq!(duel(None, 4), [Blocked, Blocked, Broken, Hit]);
    // Raised just before the strike, six blows are stopped; 0.45 s before
    // the contact four, and then the bar is below a quarter and the block
    // does not rise; 0.6 s three, and the fourth breaks.
    let six = [Blocked; 6];
    assert_eq!(duel(Some(160_000), 7)[..], [&six[..], &[Hit]].concat());
    assert_eq!(
        duel(Some(450_000), 5),
        [Blocked, Blocked, Blocked, Blocked, Hit]
    );
    assert_eq!(duel(Some(600_000), 4), [Blocked, Blocked, Blocked, Broken]);
}

#[test]
fn pressing_again_on_a_raised_block_restarts_its_age() {
    // A release and a press inside one step: the block is as old as the
    // new press, not as the old one.
    let again = BlockInput {
        ready_for: 4_000,
        ..press(1.0)
    };
    let fresh = step_block(raised(80_000), &again, STEP);
    assert_eq!((fresh.block, fresh.refused), (raised(4_000), false));
    // With too little stamina the new press is refused and the block
    // stays down.
    let tired = step_block(raised(80_000), &press(0.249_99), STEP);
    assert_eq!((tired.block, tired.refused), (Block::default(), true));
}

#[test]
fn a_press_during_the_own_blow_with_too_little_stamina_is_refused_at_once() {
    let during = BlockInput {
        blow: true,
        ..press(0.249_99)
    };
    let no = step_block(Block::default(), &during, STEP);
    assert_eq!((no.block, no.refused), (Block::default(), true));
    // Held on, it stays quiet.
    let held = BlockInput {
        button: Button::Held,
        ..during
    };
    let quiet = step_block(Block::default(), &held, STEP);
    assert_eq!((quiet.block, quiet.refused), (Block::default(), false));
}

/// A direction on the ground whose length the vector maths finds to be
/// exactly 1, at the cosine `cos` from straight ahead (-Z), so the arc
/// test compares exactly `cos`.
fn unit_at(cos: f32) -> V3 {
    let side = (1.0 - cos * cos).sqrt().to_bits();
    (side - 64..side + 64)
        .map(|bits| V3::new(f32::from_bits(bits), 0.0, -cos))
        .find(|v| v.len().to_bits() == 1.0_f32.to_bits())
        .expect("a unit vector near the edge")
}

#[test]
fn the_exact_edge_of_the_arc_counts() {
    let edge = BLOCK_HALF_ARC_DEG.to_radians().cos();
    let view = V3::new(0.0, -0.3, -1.0);
    let on = unit_at(edge);
    assert_eq!(view.horizontal().normalize().dot(on), edge);
    assert!(in_block_arc(view, on), "the edge counts");
    let mirrored = V3::new(-on.x, 0.0, on.z);
    assert!(in_block_arc(view, mirrored), "on both sides");
    // Higher up, the guard is still at the edge on the ground.
    assert!(in_block_arc(view, V3::new(on.x, 0.9, on.z)));
    let past = unit_at(f32::from_bits(edge.to_bits() - 1));
    assert!(!in_block_arc(view, past), "just past the edge it does not");
}

const SWORD: StepStart = StepStart {
    down: false,
    sword: true,
    blow: false,
};

fn contact(at: Micros, strike: Micros) -> Moment {
    Moment {
        at,
        cut: Cut::Contact(Incoming {
            strike,
            from_front: true,
            damage: 50.0,
        }),
    }
}

fn edge(at: Micros, cut: Cut) -> Moment {
    Moment { at, cut }
}

#[test]
fn a_block_raised_after_the_contact_in_the_same_step_is_a_hit() {
    let mut block = Block::default();
    let mut h = Health::default();
    let moments = [contact(4_000, 150_000), edge(7_000, Cut::Press)];
    let end = run_step(&mut block, &mut h, SWORD, &moments, STEP);
    assert_eq!(
        end.met,
        [Met {
            moment: 0,
            guarded: Guarded::Hit,
            damage: 50.0,
        }]
    );
    assert!(!end.refused);
    assert_eq!(block, raised(3_000));
}

#[test]
fn a_release_after_the_contact_in_the_same_step_still_blocks() {
    let held = StepStart {
        down: true,
        ..SWORD
    };
    let mut block = raised(600_000);
    let mut h = Health::default();
    let moments = [contact(3_000, 150_000), edge(6_000, Cut::Release)];
    let end = run_step(&mut block, &mut h, held, &moments, STEP);
    assert_eq!(
        end.met,
        [Met {
            moment: 0,
            guarded: Guarded::Blocked,
            damage: 0.0,
        }]
    );
    assert_eq!(
        block,
        Block {
            no_regen: BLOCK_NO_REGEN - 7_000,
            ..Block::default()
        }
    );
    // At the same moment the contact comes first: a release then still
    // blocks, a press then is too late.
    let mut up = raised(600_000);
    let tie = [edge(3_000, Cut::Release), contact(3_000, 150_000)];
    let end = run_step(&mut up, &mut Health::default(), held, &tie, STEP);
    assert_eq!(
        (end.met[0].moment, end.met[0].guarded),
        (1, Guarded::Blocked)
    );
    let mut down = Block::default();
    let late = [edge(3_000, Cut::Press), contact(3_000, 0)];
    let end = run_step(&mut down, &mut Health::default(), SWORD, &late, STEP);
    assert_eq!(end.met[0].guarded, Guarded::Hit);
    assert_eq!(down, raised(7_000));
}

#[test]
fn a_release_and_a_press_in_one_step_restart_the_age() {
    let held = StepStart {
        down: true,
        ..SWORD
    };
    let mut block = raised(80_000);
    let moments = [edge(3_000, Cut::Release), edge(6_000, Cut::Press)];
    let end = run_step(&mut block, &mut Health::default(), held, &moments, STEP);
    assert_eq!((block, end), (raised(4_000), StepEnd::default()));
}

#[test]
fn moments_come_in_any_order_and_late_ones_count_at_the_end() {
    let mut block = Block::default();
    let mut h = Health::default();
    let moments = [contact(50_000, 5_000), edge(2_000, Cut::Press)];
    let end = run_step(&mut block, &mut h, SWORD, &moments, STEP);
    assert_eq!(
        end.met,
        [Met {
            moment: 0,
            guarded: Guarded::Blocked,
            damage: 0.0,
        }]
    );
    assert_eq!(
        block,
        Block {
            no_regen: BLOCK_NO_REGEN,
            ..raised(8_000)
        }
    );
    // A press beyond the step raises the block at its very end.
    let mut late = Block::default();
    run_step(&mut late, &mut h, SWORD, &[edge(20_000, Cut::Press)], STEP);
    assert_eq!(late, raised(0));
}

#[test]
fn a_block_pressed_during_the_own_blow_rises_at_its_end_inside_the_step() {
    let cutting = StepStart {
        blow: true,
        ..SWORD
    };
    let mut block = Block::default();
    let mut h = with_stamina(1.0);
    let moments = [edge(1_000, Cut::Press), edge(7_000, Cut::BlowEnds)];
    let end = run_step(&mut block, &mut h, cutting, &moments, STEP);
    assert_eq!((block, end.refused), (raised(3_000), false));
    // Too tired: refused at the press, mid-blow.
    let mut tired = with_stamina(0.2);
    let mut down = Block::default();
    let end = run_step(&mut down, &mut tired, cutting, &moments, STEP);
    assert_eq!((down, end.refused), (Block::default(), true));
}

/// The moments of a whole step split into its two halves, with the start
/// of the second half as the first leaves it.
fn halves(start: StepStart, moments: &[Moment]) -> (Vec<Moment>, StepStart, Vec<Moment>) {
    let half = STEP / 2;
    let (first, second): (Vec<Moment>, Vec<Moment>) = moments.iter().partition(|m| m.at < half);
    let mut mid = start;
    for m in &first {
        match m.cut {
            Cut::Press => mid.down = true,
            Cut::Release => mid.down = false,
            Cut::BlowStarts => mid.blow = true,
            Cut::BlowEnds => mid.blow = false,
            Cut::Contact(_) => {}
        }
    }
    let second = second
        .into_iter()
        .map(|m| Moment {
            at: m.at - half,
            ..m
        })
        .collect();
    (first, mid, second)
}

#[test]
fn two_half_steps_equal_one_whole_step() {
    let held = StepStart {
        down: true,
        ..SWORD
    };
    let resting = Block {
        no_regen: 7_000,
        ..Block::default()
    };
    let cases = [
        // Idle while the time without regeneration runs out mid-step.
        (resting, 0.5, SWORD, vec![]),
        // Held up, a blocked blow, then let go.
        (
            raised(100_000),
            0.8,
            held,
            vec![contact(3_000, 150_000), edge(8_000, Cut::Release)],
        ),
        // Pressed, and a blow whose strike began after the press.
        (
            resting,
            0.6,
            SWORD,
            vec![edge(2_000, Cut::Press), contact(6_000, 3_000)],
        ),
        // Pressed late in the step, after the time without regeneration.
        (resting, 0.6, SWORD, vec![edge(9_000, Cut::Press)]),
    ];
    for (block, stamina, start, moments) in cases {
        let (mut whole, mut wh) = (block, with_stamina(stamina));
        let one = run_step(&mut whole, &mut wh, start, &moments, STEP);
        let (first, mid, second) = halves(start, &moments);
        let (mut split, mut sh) = (block, with_stamina(stamina));
        let a = run_step(&mut split, &mut sh, start, &first, STEP / 2);
        let b = run_step(&mut split, &mut sh, mid, &second, STEP / 2);
        assert_eq!(whole, split, "{moments:?}");
        close(wh.stamina, sh.stamina);
        assert_eq!(wh.hp, sh.hp);
        let outcome = |m: &[Met]| m.iter().map(|m| (m.guarded, m.damage)).collect::<Vec<_>>();
        assert_eq!(
            outcome(&one.met),
            [outcome(&a.met), outcome(&b.met)].concat()
        );
        assert_eq!(one.refused, a.refused || b.refused);
    }
}

#[test]
fn a_blow_that_starts_inside_the_step_keeps_the_block_down() {
    // The cut starts first, the press comes during it: the block waits
    // for the blow's end.
    let mut block = Block::default();
    let mut h = Health::default();
    let moments = [
        edge(2_000, Cut::BlowStarts),
        edge(5_000, Cut::Press),
        edge(8_000, Cut::BlowEnds),
    ];
    let end = run_step(&mut block, &mut h, SWORD, &moments, STEP);
    assert_eq!((block, end.refused), (raised(2_000), false));
    let mut waiting = Block::default();
    let end = run_step(&mut waiting, &mut h, SWORD, &moments[..2], STEP);
    assert_eq!((waiting, end.refused), (Block::default(), false));
    // Pressed first, then the cut starts in the same step: the blow wins
    // and the block goes down until the blow ends.
    let mut lowered = Block::default();
    let race = [edge(2_000, Cut::Press), edge(5_000, Cut::BlowStarts)];
    let end = run_step(&mut lowered, &mut h, SWORD, &race, STEP);
    assert_eq!((lowered, end.refused), (Block::default(), false));
}

/// The duel of [`duel`] run through [`run_step`]: the press at the start
/// of its step, each contact at the end of its step, and the release at
/// the contact's moment.
fn duel_in_steps(lead: Option<Micros>, count: usize) -> Vec<Guarded> {
    let when = |k: usize| 1_350_000 + 2_150_000 * u32::try_from(k).unwrap();
    let mut block = Block::default();
    let mut health = Health::default();
    let mut out = Vec::new();
    let mut down = false;
    let mut t: Micros = 0;
    while out.len() < count {
        let next = when(out.len());
        let held = lead.is_none_or(|lead| t >= next - lead);
        let start = StepStart { down, ..SWORD };
        let mut moments = Vec::new();
        if held && !down {
            moments.push(edge(0, Cut::Press));
        }
        down = held;
        t += STEP;
        if t == next {
            moments.push(contact(STEP, 150_000));
            if lead.is_some() {
                moments.push(edge(STEP, Cut::Release));
                down = false;
            }
        }
        for met in run_step(&mut block, &mut health, start, &moments, STEP).met {
            health.damage(met.damage, crate::health::DamageCause::Blade);
            out.push(met.guarded);
        }
    }
    out
}

#[test]
fn timed_blocks_against_one_guard_run_out_in_cut_steps_too() {
    use Guarded::{Blocked, Broken, Hit};
    assert_eq!(duel_in_steps(None, 4), [Blocked, Blocked, Broken, Hit]);
    let six = [Blocked; 6];
    assert_eq!(
        duel_in_steps(Some(160_000), 7)[..],
        [&six[..], &[Hit]].concat()
    );
    assert_eq!(
        duel_in_steps(Some(450_000), 5),
        [Blocked, Blocked, Blocked, Blocked, Hit]
    );
    assert_eq!(
        duel_in_steps(Some(600_000), 4),
        [Blocked, Blocked, Blocked, Broken]
    );
}
