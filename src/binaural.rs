//! Stereo beat tones and amplitude-modulated speaker tones.
//!
//! Historical enum identifiers remain stable for saved settings compatibility;
//! they represent sound-design frequency settings, not measured brain states.

use crate::settings::sanitize_f32;

/// Optional low-frequency modulation rate presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrainwaveBand {
    /// `1.5 Hz` beat on a `108.0 Hz` carrier.
    Delta,
    /// `5.0 Hz` beat on a `136.1 Hz` carrier.
    Theta,
    /// `10.0 Hz` beat on a `144.0 Hz` carrier.
    Alpha,
    /// `7.83 Hz` beat on a `128.0 Hz` carrier.
    Schumann,
    /// Beat tone generator disabled.
    Off,
}

impl BrainwaveBand {
    /// Plain-language display label for UI controls.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Delta => "Slow Beat (1.5 Hz)",
            Self::Theta => "Soft Beat (5.0 Hz)",
            Self::Alpha => "Steady Beat (10.0 Hz)",
            Self::Schumann => "Mid Beat (7.83 Hz)",
            Self::Off => "Disabled",
        }
    }

    /// Modulation / difference frequency in hertz.
    pub fn target_beat_freq(&self) -> f32 {
        match self {
            Self::Delta => 1.5,
            Self::Theta => 5.0,
            Self::Alpha => 10.0,
            Self::Schumann => 7.83,
            Self::Off => 0.0,
        }
    }

    /// Base carrier sine frequency in hertz.
    pub fn carrier_freq(&self) -> f32 {
        match self {
            Self::Delta => 108.0,
            Self::Theta => 136.1,
            Self::Alpha => 144.0,
            Self::Schumann => 128.0,
            Self::Off => 100.0,
        }
    }

    /// Decodes a persisted settings code, defaulting unknown values to `Off`.
    pub fn from_u8(code: u8) -> Self {
        match code {
            1 => Self::Delta,
            2 => Self::Theta,
            3 => Self::Alpha,
            4 => Self::Schumann,
            _ => Self::Off,
        }
    }

    /// Encodes the preset as a stable persisted settings code.
    pub fn to_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Delta => 1,
            Self::Theta => 2,
            Self::Alpha => 3,
            Self::Schumann => 4,
        }
    }
}

/// Output routing strategy for optional beat tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcousticDeliveryMode {
    /// Separate left and right sine tones separated by the target beat rate.
    Headphones,
    /// Identical amplitude-modulated tone sent to both stereo channels.
    NightstandSpeakers,
}

impl AcousticDeliveryMode {
    /// Display label for UI controls.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Headphones => "Headphones (Stereo Beat)",
            Self::NightstandSpeakers => "Speakers (Pulsed Tone)",
        }
    }

    /// Short description shown as hover help text.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Headphones => {
                "Separate left and right tones; stereo headphones maintain channel separation."
            }
            Self::NightstandSpeakers => "A tone with changing amplitude at the selected beat rate.",
        }
    }

    /// Decodes a persisted settings code, defaulting unknown values to `Headphones`.
    pub fn from_u8(code: u8) -> Self {
        match code {
            1 => Self::NightstandSpeakers,
            _ => Self::Headphones,
        }
    }

    /// Encodes the mode as a stable persisted settings code.
    pub fn to_u8(self) -> u8 {
        match self {
            Self::Headphones => 0,
            Self::NightstandSpeakers => 1,
        }
    }
}

/// Pure, allocation-free beat-tone synthesizer state.
pub struct BinauralEngine {
    /// Active beat preset (`Off` produces exact silence).
    pub band: BrainwaveBand,
    /// Output routing mode (headphones vs speakers).
    pub delivery_mode: AcousticDeliveryMode,
    /// Normalized mix level in `[0.0, 1.0]`.
    pub intensity: f32,
    phase_l: f32,
    phase_r: f32,
    iso_phase: f32,
    sample_rate: f32,
    step_l: f32,
    step_r: f32,
    step_iso: f32,
    cached_band: BrainwaveBand,
}

impl BinauralEngine {
    /// Initializes phase accumulators for `sample_rate` (sanitized to `8–384 kHz`).
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sanitize_f32(sample_rate, 8000.0, 384_000.0, 48_000.0);
        let mut engine = Self {
            band: BrainwaveBand::Off,
            delivery_mode: AcousticDeliveryMode::Headphones,
            intensity: 0.25,
            phase_l: 0.0,
            phase_r: 0.0,
            iso_phase: 0.0,
            sample_rate,
            step_l: 0.0,
            step_r: 0.0,
            step_iso: 0.0,
            cached_band: BrainwaveBand::Delta, // force update_steps on init
        };
        engine.update_steps();
        engine
    }

    #[inline]
    fn update_steps(&mut self) {
        if self.band == self.cached_band {
            return;
        }
        self.cached_band = self.band;
        if self.band == BrainwaveBand::Off {
            self.step_l = 0.0;
            self.step_r = 0.0;
            self.step_iso = 0.0;
            return;
        }

        let carrier = self.band.carrier_freq();
        let beat = self.band.target_beat_freq();
        let twopi = std::f32::consts::TAU;

        let freq_l = carrier - beat * 0.5;
        let freq_r = carrier + beat * 0.5;

        self.step_l = (twopi * freq_l) / self.sample_rate;
        self.step_r = (twopi * freq_r) / self.sample_rate;
        self.step_iso = (twopi * beat) / self.sample_rate;
    }

    /// Generates the next stereo sample pair, bounded within `[-0.18, +0.18]`.
    #[inline]
    pub fn process_sample(&mut self) -> (f32, f32) {
        let intensity = sanitize_f32(self.intensity, 0.0, 1.0, 0.0);
        if self.band == BrainwaveBand::Off || intensity <= 0.001 {
            return (0.0, 0.0);
        }

        if self.band != self.cached_band {
            self.update_steps();
        }

        let tau = std::f32::consts::TAU;

        self.phase_l += self.step_l;
        if !self.phase_l.is_finite() || self.phase_l > tau {
            self.phase_l = if self.phase_l.is_finite() {
                self.phase_l - tau
            } else {
                0.0
            };
        }

        self.phase_r += self.step_r;
        if !self.phase_r.is_finite() || self.phase_r > tau {
            self.phase_r = if self.phase_r.is_finite() {
                self.phase_r - tau
            } else {
                0.0
            };
        }

        self.iso_phase += self.step_iso;
        if !self.iso_phase.is_finite() || self.iso_phase > tau {
            self.iso_phase = if self.iso_phase.is_finite() {
                self.iso_phase - tau
            } else {
                0.0
            };
        }

        match self.delivery_mode {
            AcousticDeliveryMode::Headphones => {
                let out_l = self.phase_l.sin() * intensity * 0.16;
                let out_r = self.phase_r.sin() * intensity * 0.16;
                (out_l, out_r)
            }
            AcousticDeliveryMode::NightstandSpeakers => {
                let carrier = self.phase_l.sin();
                let pulse = 0.5 + 0.5 * self.iso_phase.cos();
                let monaural = carrier * (0.45 + 0.55 * pulse) * intensity * 0.18;
                (monaural, monaural)
            }
        }
    }
}
