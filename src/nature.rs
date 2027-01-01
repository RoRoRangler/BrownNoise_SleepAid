//! Procedural natural soundscape synthesizer in safe Rust.
//!
//! All textures are synthesized in real time from deterministic Xorshift noise
//! and low-order filters with zero audio files or heap allocations.

use crate::settings::sanitize_f32;

/// Selectable ambient texture layer mixed under the main noise bed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NatureSoundscape {
    /// Ambient texture disabled.
    Off,
    /// Filtered noise bed with randomized stereo droplet envelopes.
    RainOnWindow,
    /// Slow 10-second sinusoidal surf swell modulating low-pass filtered noise.
    OceanSurf,
    /// Very slow gusting breeze modulation (`0.05 Hz`).
    ForestBreeze,
    /// Occasional soft low-frequency thunder rumble.
    RollingThunder,
}

impl NatureSoundscape {
    /// Plain-language display label for UI controls.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Off => "Disabled",
            Self::RainOnWindow => "Gentle Rain on Window",
            Self::OceanSurf => "Ocean Surf Swells (10s Cycle)",
            Self::ForestBreeze => "Night Forest Breeze",
            Self::RollingThunder => "Distant Rolling Thunder",
        }
    }

    /// Decodes a persisted settings code, defaulting unknown values to `Off`.
    pub fn from_u8(code: u8) -> Self {
        match code {
            1 => Self::RainOnWindow,
            2 => Self::OceanSurf,
            3 => Self::ForestBreeze,
            4 => Self::RollingThunder,
            _ => Self::Off,
        }
    }

    /// Encodes the soundscape as a stable persisted settings code.
    pub fn to_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::RainOnWindow => 1,
            Self::OceanSurf => 2,
            Self::ForestBreeze => 3,
            Self::RollingThunder => 4,
        }
    }
}

/// Pure, allocation-free procedural nature texture generator.
pub struct NatureEngine {
    /// Active texture layer (`Off` returns exact silence).
    pub soundscape: NatureSoundscape,
    /// Normalized mix level in `[0.0, 1.0]`.
    pub volume: f32,
    sample_rate: f32,
    rng_state: u32,

    // Rain state
    rain_drop_env: f32,
    rain_pan: f32,
    rain_lpf_l: f32,
    rain_lpf_r: f32,

    // Ocean state
    ocean_phase: f32,
    ocean_step: f32,
    ocean_lpf_l: f32,
    ocean_lpf_r: f32,

    // Wind state
    wind_phase: f32,
    wind_step: f32,
    wind_lpf_l: f32,
    wind_lpf_r: f32,

    // Thunder state
    thunder_env: f32,
    thunder_rumble: f32,
}

impl NatureEngine {
    /// Initializes oscillator increments for `sample_rate` (sanitized to `8–384 kHz`).
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sanitize_f32(sample_rate, 8000.0, 384_000.0, 48_000.0);
        let twopi = std::f32::consts::TAU;
        Self {
            soundscape: NatureSoundscape::RainOnWindow,
            volume: 0.20,
            sample_rate,
            rng_state: 0x8543_2917,
            rain_drop_env: 0.0,
            rain_pan: 0.5,
            rain_lpf_l: 0.0,
            rain_lpf_r: 0.0,
            ocean_phase: 0.0,
            ocean_step: (twopi * 0.10) / sample_rate,
            ocean_lpf_l: 0.0,
            ocean_lpf_r: 0.0,
            wind_phase: 0.0,
            wind_step: (twopi * 0.05) / sample_rate,
            wind_lpf_l: 0.0,
            wind_lpf_r: 0.0,
            thunder_env: 0.0,
            thunder_rumble: 0.0,
        }
    }

    #[inline]
    fn next_rng_u32(&mut self) -> u32 {
        if self.rng_state == 0 {
            self.rng_state = 0x8543_2917;
        }
        self.rng_state ^= self.rng_state << 13;
        self.rng_state ^= self.rng_state >> 17;
        self.rng_state ^= self.rng_state << 5;
        self.rng_state
    }

    #[inline]
    fn fast_noise(&mut self) -> f32 {
        ((self.next_rng_u32() as f32) / 2_147_483_648.0) - 1.0
    }

    #[inline]
    fn fast_unit(&mut self) -> f32 {
        (self.next_rng_u32() as f32) / 4_294_967_296.0
    }

    /// Generates the next stereo sample pair, clamped finite within `[-2.0, +2.0]`.
    #[inline]
    pub fn process_sample(&mut self) -> (f32, f32) {
        let volume = sanitize_f32(self.volume, 0.0, 1.0, 0.0);
        if self.soundscape == NatureSoundscape::Off || volume <= 0.001 {
            return (0.0, 0.0);
        }

        let tau = std::f32::consts::TAU;

        let (out_l, out_r) = match self.soundscape {
            NatureSoundscape::RainOnWindow => {
                if self.fast_unit() < (45.0 / self.sample_rate) {
                    self.rain_drop_env = 0.6 + 0.4 * self.fast_unit();
                    self.rain_pan = 0.15 + 0.70 * self.fast_unit();
                }

                self.rain_drop_env *= 0.994;

                let noise_l = self.fast_noise();
                let noise_r = self.fast_noise();

                let alpha = 0.08f32;
                self.rain_lpf_l += alpha * (noise_l - self.rain_lpf_l);
                self.rain_lpf_r += alpha * (noise_r - self.rain_lpf_r);

                let ambient_l = self.rain_lpf_l * 0.06;
                let ambient_r = self.rain_lpf_r * 0.06;

                let droplet_l = self.rain_lpf_l * self.rain_drop_env * (1.0 - self.rain_pan) * 0.35;
                let droplet_r = self.rain_lpf_r * self.rain_drop_env * self.rain_pan * 0.35;

                (
                    (ambient_l + droplet_l) * volume,
                    (ambient_r + droplet_r) * volume,
                )
            }

            NatureSoundscape::OceanSurf => {
                self.ocean_phase += self.ocean_step;
                if !self.ocean_phase.is_finite() || self.ocean_phase > tau {
                    self.ocean_phase = if self.ocean_phase.is_finite() {
                        self.ocean_phase - tau
                    } else {
                        0.0
                    };
                }

                let swell = 0.5 + 0.5 * self.ocean_phase.sin();
                let swell_mod = swell * swell;

                let noise_l = self.fast_noise();
                let noise_r = self.fast_noise();

                let lpf_alpha = (0.015 + 0.08 * swell_mod).clamp(0.01, 0.20);
                self.ocean_lpf_l += lpf_alpha * (noise_l - self.ocean_lpf_l);
                self.ocean_lpf_r += lpf_alpha * (noise_r - self.ocean_lpf_r);

                let amp = (0.2 + 0.8 * swell_mod) * volume * 0.45;
                (self.ocean_lpf_l * amp, self.ocean_lpf_r * amp)
            }

            NatureSoundscape::ForestBreeze => {
                self.wind_phase += self.wind_step;
                if !self.wind_phase.is_finite() || self.wind_phase > tau {
                    self.wind_phase = if self.wind_phase.is_finite() {
                        self.wind_phase - tau
                    } else {
                        0.0
                    };
                }

                let gust = 0.4 + 0.6 * self.wind_phase.sin().max(0.0);

                let noise_l = self.fast_noise();
                let noise_r = self.fast_noise();

                let alpha = (0.02 + 0.05 * gust).clamp(0.01, 0.15);
                self.wind_lpf_l += alpha * (noise_l - self.wind_lpf_l);
                self.wind_lpf_r += alpha * (noise_r - self.wind_lpf_r);

                let amp = gust * volume * 0.40;
                (self.wind_lpf_l * amp, self.wind_lpf_r * amp)
            }

            NatureSoundscape::RollingThunder => {
                if self.fast_unit() < (0.033 / self.sample_rate) {
                    self.thunder_env = 1.0;
                }

                self.thunder_env *= 0.9996;
                let white = self.fast_noise();
                self.thunder_rumble = (self.thunder_rumble + white * 0.15) * 0.98;

                let rumble_filtered = self.thunder_rumble * self.thunder_env;
                let out = (rumble_filtered * 0.6).tanh() * volume * 0.5;
                (out, out)
            }

            NatureSoundscape::Off => (0.0, 0.0),
        };

        let safe_l = if out_l.is_finite() {
            out_l.clamp(-2.0, 2.0)
        } else {
            0.0
        };
        let safe_r = if out_r.is_finite() {
            out_r.clamp(-2.0, 2.0)
        } else {
            0.0
        };
        (safe_l, safe_r)
    }
}
