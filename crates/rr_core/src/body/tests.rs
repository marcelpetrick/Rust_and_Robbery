// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::math::tests::close;

/// The player's blows as the fight design sets them (section 4.2), given
/// here as numbers: the player side builds them on [`Reach`].
const SLASH: Reach = Reach {
    level: 1.6,
    band: BAND_REACH,
};
const THRUST: Reach = Reach {
    level: 1.75,
    band: BAND_REACH,
};
const COSH: Reach = Reach {
    level: 1.5,
    band: 1.5,
};

#[test]
fn the_numbers_leave_an_arm_between_the_bodies() {
    close(BODY_CONTACT, 0.6);
    close(GUARD_STAND_OFF, 1.0);
    close(CATCH_REACH, 1.25);
    close(BAND_LOW, 0.3);
    close(BAND_HIGH, 1.6);
    close(BAND_REACH, 1.6);
    assert_eq!(
        GUARD_BLOW,
        Reach {
            level: 1.25,
            band: 1.6
        }
    );
}

#[test]
fn a_pursuing_guard_keeps_its_stand_off_and_others_only_do_not_touch() {
    close(guard_clearance(true), GUARD_STAND_OFF);
    close(guard_clearance(false), BODY_CONTACT);
}

#[test]
fn in_the_height_band_slash_thrust_and_guard_reach_1_6_m() {
    for rise in [0.30, -0.30, 1.60, -1.60, 0.9] {
        for blow in [SLASH, THRUST, GUARD_BLOW] {
            assert_eq!(blow.on_ground(rise), Some(1.6), "{blow:?} {rise}");
            assert!(blow.reaches(1.60, rise), "{blow:?} {rise}");
            assert!(!blow.reaches(1.61, rise), "{blow:?} {rise}");
        }
    }
    // A floor at 3.5 m and feet a 0.3 m step above it: in the band, though
    // the difference in f32 is a hair under 0.3.
    let (low, high) = (3.5_f32, 3.5_f32 + 0.3);
    assert!(high - low < 0.3);
    assert!(GUARD_BLOW.reaches(1.6, high - low));
}

#[test]
fn at_0_29_m_of_height_each_weapon_keeps_its_reach() {
    for rise in [0.29, -0.29, 0.0] {
        assert!(GUARD_BLOW.reaches(1.25, rise), "{rise}");
        assert!(!GUARD_BLOW.reaches(1.26, rise), "{rise}");
        assert!(THRUST.reaches(1.75, rise), "{rise}");
        assert!(!THRUST.reaches(1.76, rise), "{rise}");
        assert!(SLASH.reaches(1.6, rise), "{rise}");
        assert!(!SLASH.reaches(1.61, rise), "{rise}");
    }
}

#[test]
fn the_cosh_reaches_1_5_m_at_every_height() {
    for rise in [0.0, 0.29, 0.3, -0.3, 1.0, 1.6, -1.6] {
        assert!(COSH.reaches(1.5, rise), "{rise}");
        assert!(!COSH.reaches(1.51, rise), "{rise}");
    }
}

#[test]
fn a_player_1_7_m_up_is_out_of_reach_both_ways() {
    for blow in [SLASH, THRUST, COSH, GUARD_BLOW] {
        assert_eq!(blow.on_ground(1.7), None, "{blow:?}");
        assert_eq!(blow.on_ground(-1.7), None, "{blow:?}");
        assert!(!blow.reaches(0.0, 1.7), "{blow:?}");
        assert!(!blow.reaches(0.5, -1.7), "{blow:?}");
    }
    // Just past the band's end, beyond the tolerance of its ends.
    assert_eq!(
        GUARD_BLOW.on_ground(BAND_HIGH + 2.0 * HEIGHT_TOLERANCE),
        None
    );
}

#[test]
fn on_a_stair_the_thrust_reaches_1_6_m() {
    // The main stair: tread 1 at 0.19 m keeps the thrust's own reach,
    // tread 3 at 0.58 m is in the band.
    assert!(THRUST.reaches(1.75, 0.19));
    assert!(THRUST.reaches(1.6, 0.58));
    assert!(!THRUST.reaches(1.61, 0.58));
    assert!(THRUST.reaches(1.6, -0.58), "down the stair as well");
}

#[test]
fn on_a_45_degree_stair_a_climbing_guard_stops_at_1_0_m_and_reaches() {
    // The player stands on tread 9 of a 45° stair with 0.33 m treads; a
    // pursuing guard climbs towards him in 0.05 m steps.
    let tread = 0.33_f32;
    let height = |x: f32| (x / tread).floor() * tread;
    let player = V3::new(3.0, height(3.0), 0.0);
    let mut guard = V3::new(0.0, 0.0, 0.0);
    for _ in 0..200 {
        let x = guard.x + 0.05;
        let to = V3::new(x, height(x), 0.0);
        guard = keep_clear(guard, to, player, guard_clearance(true));
    }
    let gap = ground_distance(guard, player);
    assert!((0.67..=1.0).contains(&gap), "stopped {gap} m away");
    assert!(
        GUARD_BLOW.reaches(gap, player.y - guard.y),
        "{gap} {}",
        player.y - guard.y
    );
}

#[test]
fn a_step_into_a_body_stops_at_its_edge() {
    let other = V3::new(0.0, 0.0, 0.0);
    let from = V3::new(1.0, 0.0, 0.0);
    let to = V3::new(0.2, 0.0, 0.0);
    let end = keep_clear(from, to, other, BODY_CONTACT);
    assert_eq!(end, V3::new(0.6, 0.0, 0.0));
    // Straight onto the other body's centre: held at the edge on the
    // side it came from.
    let end = keep_clear(from, other, other, BODY_CONTACT);
    assert_eq!(end, V3::new(0.6, 0.0, 0.0));
}

#[test]
fn a_glancing_step_slides_along_the_edge() {
    let other = V3::new(0.0, 0.0, 0.0);
    let from = V3::new(0.6, 0.0, 0.0);
    let to = V3::new(0.5, 0.0, 0.2);
    let end = keep_clear(from, to, other, BODY_CONTACT);
    close(ground_distance(end, other), BODY_CONTACT);
    assert!(end.z > 0.15 && end.x < from.x, "slid round: {end:?}");
}

#[test]
fn a_body_left_on_the_edge_by_rounding_still_slides_on() {
    let other = V3::new(0.0, 0.0, 0.0);
    // One rounding error inside the edge, as the last step left it.
    let from = V3::new(0.599_999_9, 0.0, 0.0);
    let to = V3::new(0.59, 0.0, 0.05);
    let end = keep_clear(from, to, other, BODY_CONTACT);
    assert!(end.z > 0.04, "slid on: {end:?}");
    close(ground_distance(end, other), BODY_CONTACT);
}

#[test]
fn a_step_straight_at_a_body_goes_round_it() {
    let other = V3::new(0.0, 0.0, 0.0);
    let from = V3::new(1.0, 0.0, 0.0);
    // The first step makes most of its way and stops at the edge.
    let edge = V3::new(0.6, 0.0, 0.0);
    assert_eq!(
        step_round(from, V3::new(0.5, 0.0, 0.0), other, BODY_CONTACT),
        edge
    );
    // From the edge, straight on would not move at all: it goes round.
    let end = step_round(edge, V3::new(0.5, 0.0, 0.0), other, BODY_CONTACT);
    close(ground_distance(end, other), BODY_CONTACT);
    assert!((ground_distance(end, edge) - 0.1).abs() < 0.01, "{end:?}");
    // Anticlockwise on a map with north (-z) up: from east to north.
    assert!(end.z < -0.09, "went round: {end:?}");
    // A glancing step slides as with keep_clear, a free one is kept.
    let glance = V3::new(0.5, 0.0, 0.3);
    assert_eq!(
        step_round(edge, glance, other, BODY_CONTACT),
        keep_clear(edge, glance, other, BODY_CONTACT)
    );
    let free = V3::new(1.5, 0.0, 0.0);
    assert_eq!(step_round(from, free, other, BODY_CONTACT), free);
    assert_eq!(step_round(from, from, other, BODY_CONTACT), from);
    // An overlapping body is only held, never thrown out to the edge.
    let inside = V3::new(0.3, 0.0, 0.0);
    let deeper = V3::new(0.2, 0.0, 0.0);
    assert_eq!(step_round(inside, deeper, other, BODY_CONTACT), inside);
}

#[test]
fn steps_that_stay_clear_or_change_floor_are_kept() {
    let other = V3::new(0.0, 0.0, 0.0);
    let from = V3::new(1.0, 0.0, 0.0);
    let away = V3::new(1.5, 0.0, 0.0);
    assert_eq!(keep_clear(from, away, other, BODY_CONTACT), away);
    let past = V3::new(0.6, 0.0, 0.1);
    assert_eq!(keep_clear(from, past, other, BODY_CONTACT), past);
    let upstairs = V3::new(0.1, 1.0, 0.0);
    assert_eq!(keep_clear(from, upstairs, other, BODY_CONTACT), upstairs);
}

#[test]
fn an_overlapping_body_may_step_out_but_not_further_in() {
    let other = V3::new(0.0, 0.0, 0.0);
    let from = V3::new(0.3, 0.0, 0.0);
    let out = V3::new(0.4, 0.0, 0.0);
    assert_eq!(keep_clear(from, out, other, BODY_CONTACT), out);
    let sideways = V3::new(0.3, 0.0, 0.05);
    assert_eq!(keep_clear(from, sideways, other, BODY_CONTACT), sideways);
    let inward = V3::new(0.2, 0.0, 0.0);
    assert_eq!(keep_clear(from, inward, other, BODY_CONTACT), from);
}

#[test]
fn ground_distance_ignores_height() {
    close(
        ground_distance(V3::new(0.0, 1.6, 0.0), V3::new(3.0, -7.0, 4.0)),
        5.0,
    );
}

#[test]
fn guards_meet_head_on_only_walking_towards_each_other() {
    let east = V3::new(1.0, 0.0, 0.0);
    let west = V3::new(-1.0, 0.0, 0.0);
    let north = V3::new(0.0, 0.0, -1.0);
    assert!(head_on(east, west));
    assert!(head_on(east, V3::new(-1.0, 0.0, 0.9)), "just over 90°");
    assert!(!head_on(east, north), "90° apart");
    assert!(!head_on(east, east));
    assert!(!head_on(east, V3::ZERO), "he stands");
    assert!(!head_on(V3::ZERO, west));
    assert!(same_way(east, east));
    assert!(same_way(east, north), "90° apart");
    assert!(!same_way(east, west));
    assert!(!same_way(east, V3::ZERO));
    assert!(!same_way(V3::ZERO, east));
}

#[test]
fn a_hunting_guard_has_right_of_way_and_else_the_higher_id_gives_way() {
    let (one, two) = (GuardId(1), GuardId(2));
    assert!(!gives_way((one, true), (two, false)), "hunting over calm");
    assert!(gives_way((one, false), (two, true)), "calm gives way");
    assert!(gives_way((two, false), (one, false)));
    assert!(!gives_way((one, false), (two, false)));
    assert!(gives_way((two, true), (one, true)));
    assert!(!gives_way((one, true), (two, true)));
}

#[test]
fn a_guard_has_passed_once_he_is_a_body_behind() {
    let me = V3::new(0.0, 0.0, 0.0);
    let ahead = V3::new(2.0, 0.0, 0.0);
    assert!(!has_passed(me, ahead, V3::new(1.0, 0.0, 0.0)), "in front");
    assert!(!has_passed(me, ahead, V3::new(-0.6, 0.0, 0.3)), "beside");
    assert!(has_passed(me, ahead, V3::new(-0.61, 0.0, 0.3)));
}

#[test]
fn a_guard_stands_beside_a_path_a_body_away_from_its_line() {
    let walker = V3::new(0.0, 0.0, 0.0);
    let east = V3::new(3.0, 0.0, 0.0);
    assert!(!beside_path(V3::new(2.0, 0.0, 0.59), walker, east));
    assert!(beside_path(V3::new(2.0, 0.0, -0.61), walker, east));
    assert!(
        beside_path(V3::new(-4.0, 1.0, 0.7), walker, east),
        "behind him too"
    );
}
