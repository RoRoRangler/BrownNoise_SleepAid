//! Persistent, bounded, sanitized application settings stored locally as JSON.

use crate::audio::{Profile, WakeSoundscape};
use crate::binaural::{AcousticDeliveryMode, BrainwaveBand};
use crate::breath_guide::BreathingTechnique;
use crate::eq_presets::AcousticTargetProfile;
use crate::nature::NatureSoundscape;
use crate::storage;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Maps any `f32` (including `NaN`, `+inf`, `-inf`, and out-of-range values)
/// into `[min, max]`, falling back to `default` for non-finite inputs.
///
/// Checking `is_finite()` before `clamp()` is critical because
/// `f32::NAN.clamp(a, b)` evaluates to `NaN` in IEEE 754 / Rust.
#[inline]
pub fn sanitize_f32(val: f32, min: f32, max: f32, default: f32) -> f32 {
    if val.is_finite() {
        val.clamp(min, max)
    } else {
        default
    }
}

/// User preferences persisted to disk.
///
/// Unknown fields from older versions are intentionally ignored so legacy
/// configuration files continue to load cleanly without migration errors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Master output gain in `[0.0, 1.0]`.
    #[serde(default = "default_volume")]
    pub volume: f32,
    /// Low-pass filter cutoff in `[100.0, 3000.0]` Hz.
    #[serde(default = "default_lpf")]
    pub lpf: f32,
    /// High-pass filter cutoff in `[20.0, 500.0]` Hz.
    #[serde(default = "default_hpf")]
    pub hpf: f32,
    /// Encoded `Profile` variant (`0..=3`).
    #[serde(default)]
    pub profile_code: u8,
    /// Ten-band linear EQ gains (`31.25 Hz`–`16 kHz`), each in `[0.0, 2.5]`.
    #[serde(default = "default_eq_gains")]
    pub eq_gains: [f32; 10],
    /// Sleep timer duration in minutes (`0` = continuous, max `1440`).
    #[serde(default = "default_timer_mins")]
    pub timer_mins: u32,
    /// Encoded `BrainwaveBand` variant (`0..=4`).
    #[serde(default)]
    pub binaural_band_code: u8,
    /// Optional beat-tone mix level in `[0.0, 1.0]`.
    #[serde(default = "default_binaural_intensity")]
    pub binaural_intensity: f32,
    /// Encoded `NatureSoundscape` variant (`0..=4`).
    #[serde(default = "default_nature_sound_code")]
    pub nature_sound_code: u8,
    /// Optional ambient texture mix level in `[0.0, 1.0]`.
    #[serde(default = "default_nature_volume")]
    pub nature_volume: f32,
    /// Display background theme index (`0..=6`).
    #[serde(default)]
    pub bg_theme_code: u8,
    /// Encoded `BreathingTechnique` variant (`0..=3`).
    #[serde(default)]
    pub breathing_technique_code: u8,
    /// Encoded `AcousticTargetProfile` variant (`0..=4`).
    #[serde(default)]
    pub acoustic_target_code: u8,
    /// Morning alarm hour (`0..=23`).
    #[serde(default = "default_wake_hour")]
    pub wake_hour: u8,
    /// Morning alarm minute (`0..=59`).
    #[serde(default)]
    pub wake_minute: u8,
    /// Encoded `WakeSoundscape` variant (`0..=3`).
    #[serde(default)]
    pub wake_sound_code: u8,
    /// Whether the gentle morning wake alarm is armed.
    #[serde(default)]
    pub alarm_enabled: bool,
    /// Encoded `AcousticDeliveryMode` variant (`0..=1`).
    #[serde(default)]
    pub delivery_mode_code: u8,
    /// Whether the 45-minute fall-asleep volume/LPF taper is enabled.
    #[serde(default = "default_true")]
    pub sleep_descent_enabled: bool,
    /// Whether the subtle low-end cushion EQ boost is enabled.
    #[serde(default)]
    pub transient_shield_enabled: bool,
}

fn default_volume() -> f32 {
    0.75
}

fn default_lpf() -> f32 {
    300.0
}

fn default_hpf() -> f32 {
    30.0
}

fn default_eq_gains() -> [f32; 10] {
    [1.8, 1.6, 1.3, 1.0, 0.7, 0.5, 0.3, 0.2, 0.1, 0.05]
}

fn default_timer_mins() -> u32 {
    480
}

fn default_binaural_intensity() -> f32 {
    0.25
}

fn default_nature_sound_code() -> u8 {
    NatureSoundscape::RainOnWindow.to_u8()
}

fn default_nature_volume() -> f32 {
    0.20
}

fn default_wake_hour() -> u8 {
    7
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            volume: default_volume(),
            lpf: default_lpf(),
            hpf: default_hpf(),
            profile_code: Profile::Deep.to_u8(),
            eq_gains: default_eq_gains(),
            timer_mins: default_timer_mins(),
            binaural_band_code: BrainwaveBand::Off.to_u8(),
            binaural_intensity: default_binaural_intensity(),
            delivery_mode_code: AcousticDeliveryMode::Headphones.to_u8(),
            nature_sound_code: default_nature_sound_code(),
            nature_volume: default_nature_volume(),
            bg_theme_code: 0,
            breathing_technique_code: BreathingTechnique::NaturalCycle.to_u8(),
            acoustic_target_code: AcousticTargetProfile::FlatReference.to_u8(),
            wake_hour: default_wake_hour(),
            wake_minute: 0,
            wake_sound_code: WakeSoundscape::GregorianChant.to_u8(),
            alarm_enabled: false,
            sleep_descent_enabled: true,
            transient_shield_enabled: false,
        }
    }
}

impl AppSettings {
    /// Max accepted settings file size (1 MiB).
    pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

    /// Clamps every numeric field and normalizes every enum code to valid
    /// runtime domains, guaranteeing safe values even after manual edits or
    /// corrupted JSON.
    pub fn sanitized(mut self) -> Self {
        let def_eq = default_eq_gains();
        self.volume = sanitize_f32(self.volume, 0.0, 1.0, default_volume());
        self.lpf = sanitize_f32(self.lpf, 100.0, 3000.0, default_lpf());
        self.hpf = sanitize_f32(self.hpf, 20.0, 500.0, default_hpf());
        self.profile_code = Profile::from_u8(self.profile_code).to_u8();
        for (slot, &def) in self.eq_gains.iter_mut().zip(def_eq.iter()) {
            *slot = sanitize_f32(*slot, 0.0, 2.5, def);
        }
        self.timer_mins = self.timer_mins.min(1440);
        self.binaural_band_code = BrainwaveBand::from_u8(self.binaural_band_code).to_u8();
        self.binaural_intensity = sanitize_f32(
            self.binaural_intensity,
            0.0,
            1.0,
            default_binaural_intensity(),
        );
        self.delivery_mode_code = AcousticDeliveryMode::from_u8(self.delivery_mode_code).to_u8();
        self.nature_sound_code = NatureSoundscape::from_u8(self.nature_sound_code).to_u8();
        self.nature_volume = sanitize_f32(self.nature_volume, 0.0, 1.0, default_nature_volume());
        self.bg_theme_code = self.bg_theme_code.min(6);
        self.breathing_technique_code =
            BreathingTechnique::from_u8(self.breathing_technique_code).to_u8();
        self.acoustic_target_code =
            AcousticTargetProfile::from_u8(self.acoustic_target_code).to_u8();
        self.wake_hour = self.wake_hour.min(23);
        self.wake_minute = self.wake_minute.min(59);
        self.wake_sound_code = WakeSoundscape::from_u8(self.wake_sound_code).to_u8();
        self
    }

    /// Returns the path to `settings.json` inside the platform config directory.
    pub fn config_path() -> Option<PathBuf> {
        storage::app_data_dir().map(|dir| dir.join("settings.json"))
    }

    /// Loads and sanitizes settings from disk, returning defaults if missing,
    /// oversized, symlinked, or malformed.
    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Some(data) = storage::read_bounded_string(&path, Self::MAX_FILE_BYTES) else {
            return Self::default();
        };
        serde_json::from_str::<AppSettings>(&data)
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    /// Sanitizes and atomically persists settings with owner-only permissions.
    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        let clean = self.clone().sanitized();
        if let Ok(json) = serde_json::to_string_pretty(&clean) {
            let _ = storage::write_atomic_private(&path, json.as_bytes());
        }
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn proof_sanitize_f32_bounded_and_finite() {
        let val: f32 = kani::any();
        let out = sanitize_f32(val, 0.0, 1.0, 0.75);
        assert!(out.is_finite());
        assert!(out >= 0.0 && out <= 1.0);
    }

    #[kani::proof]
    fn proof_settings_sanitized_invariants() {
        let s = AppSettings {
            volume: kani::any(),
            lpf: kani::any(),
            hpf: kani::any(),
            profile_code: kani::any(),
            eq_gains: kani::any(),
            timer_mins: kani::any(),
            binaural_band_code: kani::any(),
            binaural_intensity: kani::any(),
            nature_sound_code: kani::any(),
            nature_volume: kani::any(),
            bg_theme_code: kani::any(),
            breathing_technique_code: kani::any(),
            acoustic_target_code: kani::any(),
            wake_hour: kani::any(),
            wake_minute: kani::any(),
            wake_sound_code: kani::any(),
            alarm_enabled: kani::any(),
            delivery_mode_code: kani::any(),
            sleep_descent_enabled: kani::any(),
            transient_shield_enabled: kani::any(),
        }
        .sanitized();

        assert!(s.volume.is_finite() && (0.0..=1.0).contains(&s.volume));
        assert!(s.lpf.is_finite() && (100.0..=3000.0).contains(&s.lpf));
        assert!(s.hpf.is_finite() && (20.0..=500.0).contains(&s.hpf));
        for g in s.eq_gains {
            assert!(g.is_finite() && (0.0..=2.5).contains(&g));
        }
        assert!(s.binaural_intensity.is_finite() && (0.0..=1.0).contains(&s.binaural_intensity));
        assert!(s.nature_volume.is_finite() && (0.0..=1.0).contains(&s.nature_volume));
        assert!(s.timer_mins <= 1440);
        assert!(s.wake_hour <= 23);
        assert!(s.wake_minute <= 59);
        assert!(s.bg_theme_code <= 6);
    }
}
