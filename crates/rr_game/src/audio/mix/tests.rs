// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::audio::synth::Floor;

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-4, "{a} vs {b}");
}

/// A sine of `amp` and `len` samples.
fn sine(amp: f32, len: usize) -> Vec<f32> {
    (0..len).map(|i| amp * (i as f32 * 0.31).sin()).collect()
}

#[test]
fn buses_have_their_levels() {
    close(Bus::Steps.target_db(), STEPS_DB);
    close(Bus::Effects.target_db(), EFFECTS_DB);
    close(Bus::Voice.target_db(), VOICE_DB);
    let effects = Bus::Effects.target_db();
    assert!(Bus::Voice.target_db() < effects && Bus::Steps.target_db() < effects);
    assert_eq!(bus_of(Sfx::Footstep(Floor::Wood)), Bus::Steps);
    assert_eq!(bus_of(Sfx::Landing(Floor::Stone)), Bus::Steps);
    assert_eq!(bus_of(Sfx::BoardCreak), Bus::Steps);
    assert_eq!(bus_of(Sfx::Drop(Floor::Stone)), Bus::Effects);
    assert_eq!(bus_of(Sfx::DoorThud), Bus::Effects);
    // WISH-016: menu sounds sit a little under the effects.
    close(Bus::Ui.target_db(), UI_DB);
    assert!(Bus::Ui.target_db() < effects && Bus::Ui.target_db() > Bus::Voice.target_db());
    for sfx in [Sfx::MenuKnock, Sfx::MenuPage, Sfx::MenuCoin, Sfx::MenuBack] {
        assert_eq!(bus_of(sfx), Bus::Ui);
    }
    assert_eq!(bus_of(Sfx::Rustle), Bus::Effects);
}

#[test]
fn decibels_convert_both_ways() {
    close(db(1.0), 0.0);
    close(db(0.1), -20.0);
    close(amplitude(-20.0), 0.1);
    close(amplitude(db(0.37)), 0.37);
}

#[test]
fn level_is_the_gated_rms() {
    assert_eq!(level_db(&[]), None);
    assert_eq!(level_db(&[0.0; 500]), None);
    // A full-scale square wave: 0 dB.
    let square: Vec<f32> = (0..2_205)
        .map(|i| if i % 2 == 0 { 1.0 } else { -1.0 })
        .collect();
    close(level_db(&square).unwrap(), 0.0);
    // A tail 40 dB down is below the gate and does not drag the level down.
    let mut gated = vec![0.5; BLOCK_LEN * 4];
    gated.extend(vec![0.005; BLOCK_LEN * 40]);
    close(level_db(&gated).unwrap(), db(0.5));
    // A tail only 20 dB down is inside the gate and counts.
    let mut kept = vec![0.5; BLOCK_LEN];
    kept.extend(vec![0.05; BLOCK_LEN]);
    let expected = 10.0 * 0.25_f32.midpoint(0.0025).log10();
    close(level_db(&kept).unwrap(), expected);
}

#[test]
fn gain_brings_a_clip_to_its_bus_level_under_the_ceiling() {
    assert!((gain_to(&[0.0; 10], EFFECTS_DB) - 1.0).abs() < f32::EPSILON);
    let quiet = sine(0.05, 4_410);
    let g = gain_to(&quiet, STEPS_DB);
    let loud: Vec<f32> = quiet.iter().map(|s| s * g).collect();
    assert!((level_db(&loud).unwrap() - STEPS_DB).abs() < 0.01);
    // A lone spike would need a huge gain; the ceiling stops it.
    let mut spike = vec![0.0; 4_410];
    spike[100] = 0.2;
    let g = gain_to(&spike, EFFECTS_DB);
    close(g * 0.2, CEILING);
}

#[test]
fn distance_fades_like_bevys_spatial_audio() {
    close(distance_gain(0.0), 1.0);
    close(distance_gain(3.0), 1.0);
    close(distance_gain(10.0), 1.0 / 9.0);
    close(distance_gain(20.0), 1.0 / 36.0);
    let mut last = 1.0;
    for d in 4..40 {
        let g = distance_gain(d as f32);
        assert!(g < last, "{d}");
        last = g;
    }
}

#[test]
fn volumes_follow_loudness_and_stay_in_range() {
    close(step_volume(0.0), 0.0);
    close(step_volume(-1.0), 0.0);
    close(step_volume(FULL_STEP_LOUDNESS), 1.0);
    close(step_volume(FULL_STEP_LOUDNESS * 3.0), 1.0);
    close(
        step_volume(0.6),
        (0.6 / FULL_STEP_LOUDNESS).powf(VOLUME_CURVE),
    );
    close(impact_volume(0.0), 0.0);
    close(impact_volume(-2.0), 0.0);
    close(impact_volume(FULL_IMPACT_LOUDNESS * 2.0), 1.0);
    close(
        impact_volume(0.5),
        (0.5 / FULL_IMPACT_LOUDNESS).powf(VOLUME_CURVE),
    );
    assert!(step_volume(0.2) < step_volume(0.3));
}
