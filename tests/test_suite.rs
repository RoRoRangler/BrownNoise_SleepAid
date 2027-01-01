//! Integration tests for serialization compatibility, timers, alarm wrapping,
//! breathing guides, and atomic parameter sanitization.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use brown_noise_core::*;
use std::sync::atomic::Ordering;

#[test]
fn test_sleep_cycle_calculations() {
    assert_eq!(
        SleepAnalyticsTracker::calculate_ideal_bedtime(7, 0, 4),
        (0, 45)
    );
    assert_eq!(
        SleepAnalyticsTracker::calculate_ideal_bedtime(7, 0, 5),
        (23, 15)
    );
    assert_eq!(
        SleepAnalyticsTracker::calculate_ideal_bedtime(7, 0, 6),
        (21, 45)
    );
}

#[test]
fn test_settings_serialization_and_legacy_tolerance() {
    let settings = AppSettings::default();
    assert_eq!(settings.volume, 0.75);
    assert_eq!(settings.bg_theme_code, 0);
    assert!(settings.sleep_descent_enabled);
    assert!(!settings.transient_shield_enabled);

    let json = serde_json::to_string(&settings).expect("serialize settings");
    let loaded: AppSettings = serde_json::from_str(&json).expect("deserialize settings");
    assert_eq!(loaded.volume, settings.volume);
    assert_eq!(loaded.bg_theme_code, settings.bg_theme_code);
    assert_eq!(loaded.delivery_mode_code, settings.delivery_mode_code);

    // Legacy JSON containing retired fields must load cleanly without error.
    let legacy_json = r#"{
        "volume": 0.8,
        "lpf": 280.0,
        "hpf": 35.0,
        "profile_code": 0,
        "eq_gains": [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        "timer_mins": 360,
        "binaural_band_code": 1,
        "binaural_intensity": 0.3,
        "nature_sound_code": 0,
        "nature_volume": 0.15,
        "bg_theme_code": 0,
        "visualizer_mode_code": 2,
        "breathing_technique_code": 1,
        "acoustic_target_code": 0,
        "wake_hour": 6,
        "wake_minute": 30,
        "wake_sound_code": 1,
        "alarm_enabled": true,
        "tap_wake_enabled": true,
        "delayed_start_enabled": true,
        "auto_check_updates": true
    }"#;
    let legacy: AppSettings = serde_json::from_str::<AppSettings>(legacy_json)
        .expect("legacy JSON must parse")
        .sanitized();
    assert_eq!(legacy.volume, 0.8);
    assert_eq!(legacy.delivery_mode_code, 0);
    assert_eq!(legacy.wake_hour, 6);
    assert_eq!(legacy.wake_minute, 30);
    assert!(legacy.alarm_enabled);
}

#[test]
fn test_legacy_chrono_timestamp_deserializes_into_jiff() {
    let legacy_session_json = r#"{
        "start_time": "2026-10-12T22:15:00-04:00",
        "duration_minutes": 420,
        "profile_name": "Deep Warmth",
        "binaural_used": false,
        "nature_used": true,
        "rest_rating": 6
    }"#;
    let session: SleepSession =
        serde_json::from_str(legacy_session_json).expect("legacy session JSON must parse");
    assert_eq!(session.origin, SessionOrigin::LegacyUnknown);
    assert_eq!(session.duration_minutes, 420);
    assert_eq!(session.rest_rating, Some(6));
}

#[test]
fn test_breathing_guide_cycles() {
    let mut guide = BreathingGuideState::new();
    assert_eq!(guide.technique, BreathingTechnique::NaturalCycle);

    guide.technique = BreathingTechnique::Relaxing478;
    assert_eq!(guide.technique.total_cycle_seconds(), 19.0);

    guide.update(2.0);
    assert!(guide.expansion_factor >= 0.0 && guide.expansion_factor <= 1.0);
    assert!(guide.current_phase_label.contains("Inhale"));

    guide.update(3.0);
    assert!(guide.current_phase_label.contains("Hold"));

    guide.update(7.0);
    assert!(guide.current_phase_label.contains("Exhale"));

    guide.technique = BreathingTechnique::CoherentHRV;
    assert_eq!(guide.technique.total_cycle_seconds(), 11.0);
}

#[test]
fn test_binaural_and_delivery_modes() {
    assert_eq!(
        AcousticDeliveryMode::from_u8(0),
        AcousticDeliveryMode::Headphones
    );
    assert_eq!(
        AcousticDeliveryMode::from_u8(1),
        AcousticDeliveryMode::NightstandSpeakers
    );
    assert_eq!(AcousticDeliveryMode::Headphones.to_u8(), 0);
    assert_eq!(AcousticDeliveryMode::NightstandSpeakers.to_u8(), 1);

    assert_eq!(BrainwaveBand::from_u8(0), BrainwaveBand::Off);
    assert_eq!(BrainwaveBand::from_u8(1), BrainwaveBand::Delta);
    assert_eq!(BrainwaveBand::from_u8(2), BrainwaveBand::Theta);
    assert_eq!(BrainwaveBand::from_u8(3), BrainwaveBand::Alpha);
    assert_eq!(BrainwaveBand::from_u8(4), BrainwaveBand::Schumann);
}

#[test]
fn test_audio_params_defaults_and_sanitization() {
    let params = AudioParams::new();
    assert!(!params.is_playing());
    assert_eq!(params.delivery_mode_code.load(Ordering::Relaxed), 0);
    assert!(params.sleep_descent_enabled.load(Ordering::Relaxed));
    assert!(!params.transient_shield_enabled.load(Ordering::Relaxed));

    params.set_volume(f32::NAN);
    assert_eq!(
        f32::from_bits(params.volume_bits.load(Ordering::Relaxed)),
        0.0
    );

    params.set_volume(9.0);
    assert_eq!(
        f32::from_bits(params.volume_bits.load(Ordering::Relaxed)),
        1.0
    );

    params.set_lpf(f32::INFINITY);
    assert_eq!(
        f32::from_bits(params.lpf_bits.load(Ordering::Relaxed)),
        300.0
    );

    params.set_hpf(-50.0);
    assert_eq!(
        f32::from_bits(params.hpf_bits.load(Ordering::Relaxed)),
        20.0
    );

    params.set_playing(true);
    assert!(params.is_playing());
}

#[test]
fn test_bedtime_arbitrary_cycles_wrap() {
    for wake_h in 0..24 {
        for wake_m in [0, 15, 30, 45, 59] {
            for cycles in 1..=10 {
                let (bed_h, bed_m) =
                    SleepAnalyticsTracker::calculate_ideal_bedtime(wake_h, wake_m, cycles);
                assert!(bed_h < 24);
                assert!(bed_m < 60);
            }
        }
    }
}

#[test]
fn test_gentle_wake_alarm_progression_and_wrap() {
    assert_eq!(calculate_secs_to_alarm(6, 58, 30, 7, 0), 90);
    assert_eq!(calculate_secs_to_alarm(7, 0, 0, 7, 0), 0);
    assert_eq!(calculate_secs_to_alarm(7, 1, 30, 7, 0), -90);
    assert_eq!(calculate_secs_to_alarm(23, 59, 30, 0, 2), 150);
    assert_eq!(calculate_secs_to_alarm(0, 0, 30, 23, 58), -150);

    assert_eq!(calculate_wake_progress(90), Some(0.0));
    assert!((calculate_wake_progress(45).unwrap() - 0.5).abs() < 1e-4);
    assert_eq!(calculate_wake_progress(0), Some(1.0));
    assert_eq!(calculate_wake_progress(-180), Some(1.0));
    assert_eq!(calculate_wake_progress(91), None);
    assert_eq!(calculate_wake_progress(-181), None);
}
