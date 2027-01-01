//! Lock-free, allocation-free, formally bounded real-time audio DSP engine.
//!
//! `DspKernel` has zero dependency on `cpal` or OS audio APIs so it can be
//! exhaustively verified in unit tests, deterministic fuzzing, and Kani
//! symbolic proofs. `AudioEngine` binds `DspKernel` to the host output device
//! via `cpal`, transferring UI state solely through atomics.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;

use crate::binaural::{AcousticDeliveryMode, BinauralEngine, BrainwaveBand};
use crate::nature::{NatureEngine, NatureSoundscape};
use crate::settings::sanitize_f32;

/// Strict full-scale limiter ceiling. Mathematically guaranteed by
/// [`soft_limit`] for every finite or non-finite `f32`.
pub const LIMITER_CEILING: f32 = 0.95;
const LIMITER_DRIVE: f32 = 0.65;

/// Bounded leaky-integrator step producing brown-like noise.
///
/// Pole lies at `1 / 1.02 ≈ 0.9804 < 1` (BIBO stable). Both inputs are
/// sanitized into `[-1.0, 1.0]` before integration, guaranteeing the output is
/// always finite and strictly inside `[-1.0, 1.0]`.
#[inline]
pub fn brown_integrator_step(prev: f32, white: f32) -> f32 {
    let p = sanitize_f32(prev, -1.0, 1.0, 0.0);
    let w = sanitize_f32(white, -1.0, 1.0, 0.0);
    (p + 0.02 * w) / 1.02
}

/// Strictly bounds any post-shaper sample (including `NaN`/`±Inf`) to
/// `[-LIMITER_CEILING, +LIMITER_CEILING]`.
///
/// This pure boundary is proven symbolically with Kani so the output ceiling
/// holds regardless of the transcendental `tanh` implementation.
#[inline]
pub fn clamp_output_ceiling(shaped: f32) -> f32 {
    sanitize_f32(shaped, -LIMITER_CEILING, LIMITER_CEILING, 0.0)
}

/// Full-scale `tanh` soft limiter returning `0.0` on non-finite input and
/// strictly bounding output to `[-LIMITER_CEILING, +LIMITER_CEILING]`.
#[inline]
pub fn soft_limit(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    clamp_output_ceiling((sample * LIMITER_DRIVE).tanh() * LIMITER_CEILING)
}

/// Default 10-band EQ curve matching `Profile::Deep`.
pub const DEFAULT_EQ_GAINS: [f32; 10] = [1.8, 1.6, 1.3, 1.0, 0.7, 0.5, 0.3, 0.2, 0.1, 0.05];

/// Center frequencies (Hz) for the 10-band one-pole difference EQ.
pub const EQ_FREQS_HZ: [f32; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Primary noise-bed sculpting profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// Warm low-pass sculpted brown-like noise.
    Deep = 0,
    /// Slowly undulating wave-modulated brown-like noise.
    Ocean = 1,
    /// Low-cutoff undulating rumble texture.
    Delta = 2,
    /// Unmodulated full-bandwidth leaky-integrator noise.
    Pure = 3,
}

impl Profile {
    /// Plain-language display label for UI controls.
    pub fn title(&self) -> &'static str {
        match self {
            Profile::Deep => "Deep Warmth",
            Profile::Ocean => "Ocean Swell",
            Profile::Delta => "Low Rumble",
            Profile::Pure => "Pure Natural",
        }
    }

    /// Decodes a persisted settings code, defaulting unknown values to `Pure`.
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => Profile::Deep,
            1 => Profile::Ocean,
            2 => Profile::Delta,
            _ => Profile::Pure,
        }
    }

    /// Encodes the profile as a stable persisted settings code.
    pub fn to_u8(self) -> u8 {
        self as u8
    }
}

/// Optional synthesized soundscape ramped in during the morning wake window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeSoundscape {
    /// Harmonic low drone chord with slow amplitude swell.
    GregorianChant = 0,
    /// Rotating soft triad pad chord progression.
    BlissfulEther = 1,
    /// Inharmonic singing-bowl partial cluster.
    CelestialSingingBowl = 2,
    /// Gentle pentatonic decaying chime sequence.
    GoldenChimes = 3,
}

impl WakeSoundscape {
    /// All selectable wake soundscapes in UI display order.
    pub fn all() -> [Self; 4] {
        [
            Self::GregorianChant,
            Self::BlissfulEther,
            Self::CelestialSingingBowl,
            Self::GoldenChimes,
        ]
    }

    /// Plain-language display label for UI controls.
    pub fn title(&self) -> &'static str {
        match self {
            Self::GregorianChant => "Choir Drone",
            Self::BlissfulEther => "Warm Harp Chords",
            Self::CelestialSingingBowl => "Singing Bowls",
            Self::GoldenChimes => "Soft Chimes",
        }
    }

    /// Decodes a persisted settings code, defaulting unknown values to `GoldenChimes`.
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => WakeSoundscape::GregorianChant,
            1 => WakeSoundscape::BlissfulEther,
            2 => WakeSoundscape::CelestialSingingBowl,
            _ => WakeSoundscape::GoldenChimes,
        }
    }

    /// Encodes the wake soundscape as a stable persisted settings code.
    pub fn to_u8(self) -> u8 {
        self as u8
    }
}

/// Snapshot of audio control parameters consumed per callback buffer by
/// [`DspKernel`]. Every float is sanitized before entering the filter bank.
#[derive(Debug, Clone, Copy)]
pub struct DspInputs {
    /// Whether playback is currently active.
    pub playing: bool,
    /// Master volume gain in `[0.0, 1.0]`.
    pub volume: f32,
    /// Low-pass cutoff frequency in `[100.0, 3000.0]` Hz.
    pub lpf_hz: f32,
    /// High-pass cutoff frequency in `[20.0, 500.0]` Hz.
    pub hpf_hz: f32,
    /// Active primary noise profile.
    pub profile: Profile,
    /// Sleep-timer end fade multiplier in `[0.0, 1.0]`.
    pub timer_fade_mult: f32,
    /// Active morning alarm soundscape.
    pub wake_sound: WakeSoundscape,
    /// Morning alarm ramp progress in `[0.0, 1.0]`.
    pub wake_progress: f32,
    /// Ten-band linear EQ gains (`31.25 Hz`–`16 kHz`).
    pub eq_gains: [f32; 10],
    /// Optional beat-tone preset.
    pub binaural_band: BrainwaveBand,
    /// Optional beat-tone mix level in `[0.0, 1.0]`.
    pub binaural_intensity: f32,
    /// Stereo vs amplitude-modulated speaker routing.
    pub delivery_mode: AcousticDeliveryMode,
    /// Optional ambient texture layer.
    pub nature_sound: NatureSoundscape,
    /// Optional ambient texture mix level in `[0.0, 1.0]`.
    pub nature_volume: f32,
    /// Whether the 45-minute fall-asleep taper is active.
    pub sleep_descent_enabled: bool,
    /// Elapsed seconds in the current session (for fall-asleep taper).
    pub session_elapsed_secs: u32,
    /// Whether the subtle low-end cushion boost is active.
    pub transient_shield_enabled: bool,
}

impl Default for DspInputs {
    fn default() -> Self {
        Self {
            playing: false,
            volume: 0.75,
            lpf_hz: 300.0,
            hpf_hz: 30.0,
            profile: Profile::Deep,
            timer_fade_mult: 1.0,
            wake_sound: WakeSoundscape::GregorianChant,
            wake_progress: 0.0,
            eq_gains: DEFAULT_EQ_GAINS,
            binaural_band: BrainwaveBand::Off,
            binaural_intensity: 0.25,
            delivery_mode: AcousticDeliveryMode::Headphones,
            nature_sound: NatureSoundscape::RainOnWindow,
            nature_volume: 0.20,
            sleep_descent_enabled: true,
            session_elapsed_secs: 0,
            transient_shield_enabled: false,
        }
    }
}

/// Deterministic 32-bit Xorshift PRNG for local noise synthesis.
/// Not cryptographic; suitable solely for audio texture generation.
struct FastNoiseRng(u32);

impl FastNoiseRng {
    #[inline]
    fn next_f32(&mut self) -> f32 {
        if self.0 == 0 {
            self.0 = 0x9E37_79B9;
        }
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        ((self.0 as f32) / 2_147_483_648.0) - 1.0
    }
}

/// Pure, lock-free, allocation-free stereo DSP kernel.
pub struct DspKernel {
    sample_rate: f32,
    eq_alphas: [f32; 10],
    music_lpf_alpha: f32,
    fade_step: f32,
    ocean_step_1: f32,
    ocean_step_2: f32,
    delta_step_1: f32,
    delta_step_2: f32,
    delta_step_3: f32,

    // Filter state
    last_l: f32,
    last_r: f32,
    lp_l: f32,
    lp_r: f32,
    hp_l: f32,
    hp_r: f32,
    eq_state_l: [f32; 10],
    eq_state_r: [f32; 10],

    // Envelope & modulation phases
    main_fade: f32,
    ocean_phase_1: f32,
    ocean_phase_2: f32,
    delta_phase_1: f32,
    delta_phase_2: f32,
    delta_phase_3: f32,

    // Sub-synthesizers
    binaural: BinauralEngine,
    nature: NatureEngine,
    rng: FastNoiseRng,

    // Wake soundscape state
    choir_p1: f32,
    choir_p2: f32,
    choir_p3: f32,
    choir_p4: f32,
    harp_timer: f32,
    harp_chord_idx: usize,
    harp_p1: f32,
    harp_p2: f32,
    harp_p3: f32,
    chime_timer: f32,
    chime_step_idx: usize,
    chime_phase: f32,
    lfo_phase: f32,
    lfo2_phase: f32,
    music_lp_l: f32,
    music_lp_r: f32,
}

impl DspKernel {
    /// Creates a new DSP kernel configured for `sample_rate` (sanitized to `8–384 kHz`).
    pub fn new(sample_rate: f32) -> Self {
        let sr = sanitize_f32(sample_rate, 8000.0, 384_000.0, 48_000.0);
        let twopi = std::f32::consts::TAU;
        let mut eq_alphas = [0.0f32; 10];
        for (slot, &freq) in eq_alphas.iter_mut().zip(EQ_FREQS_HZ.iter()) {
            *slot = (twopi * freq / sr).clamp(0.005, 0.45);
        }

        Self {
            sample_rate: sr,
            eq_alphas,
            music_lpf_alpha: (twopi * 1600.0 / sr).min(0.35),
            fade_step: 1.0 / (sr * 0.08),
            ocean_step_1: twopi * 0.048 / sr,
            ocean_step_2: twopi * 0.031 / sr,
            delta_step_1: twopi * 0.042 / sr,
            delta_step_2: twopi * 0.026 / sr,
            delta_step_3: twopi * 0.059 / sr,
            last_l: 0.0,
            last_r: 0.0,
            lp_l: 0.0,
            lp_r: 0.0,
            hp_l: 0.0,
            hp_r: 0.0,
            eq_state_l: [0.0; 10],
            eq_state_r: [0.0; 10],
            main_fade: 0.0,
            ocean_phase_1: 0.0,
            ocean_phase_2: 1.3,
            delta_phase_1: 0.0,
            delta_phase_2: 2.1,
            delta_phase_3: 4.4,
            binaural: BinauralEngine::new(sr),
            nature: NatureEngine::new(sr),
            rng: FastNoiseRng(0x9E37_79B9),
            choir_p1: 0.0,
            choir_p2: 0.0,
            choir_p3: 0.0,
            choir_p4: 0.0,
            harp_timer: 0.0,
            harp_chord_idx: 0,
            harp_p1: 0.0,
            harp_p2: 0.0,
            harp_p3: 0.0,
            chime_timer: 0.0,
            chime_step_idx: 0,
            chime_phase: 0.0,
            lfo_phase: 0.0,
            lfo2_phase: 0.0,
            music_lp_l: 0.0,
            music_lp_r: 0.0,
        }
    }

    /// Resets filter accumulators so NaN/Inf can never persist across frames.
    fn reset_filters(&mut self) {
        self.last_l = 0.0;
        self.last_r = 0.0;
        self.lp_l = 0.0;
        self.lp_r = 0.0;
        self.hp_l = 0.0;
        self.hp_r = 0.0;
        self.eq_state_l = [0.0; 10];
        self.eq_state_r = [0.0; 10];
        self.music_lp_l = 0.0;
        self.music_lp_r = 0.0;
    }

    #[inline]
    fn wrap_phase(phase: &mut f32, step: f32) {
        let tau = std::f32::consts::TAU;
        *phase += step;
        if !phase.is_finite() || *phase > tau {
            *phase = if phase.is_finite() { *phase - tau } else { 0.0 };
        }
    }

    /// Renders a single stereo frame guaranteed finite and within
    /// `[-LIMITER_CEILING, +LIMITER_CEILING]`.
    #[inline]
    pub fn next_frame(&mut self, inputs: &DspInputs) -> (f32, f32) {
        let target_fade = if inputs.playing { 1.0f32 } else { 0.0f32 };
        if self.main_fade < target_fade {
            self.main_fade = (self.main_fade + self.fade_step).min(target_fade);
        } else if self.main_fade > target_fade {
            self.main_fade = (self.main_fade - self.fade_step).max(target_fade);
        }

        if self.main_fade <= 0.0001 && !inputs.playing {
            self.reset_filters();
            return (0.0, 0.0);
        }

        let vol = sanitize_f32(inputs.volume, 0.0, 1.0, 0.0);
        let lpf = sanitize_f32(inputs.lpf_hz, 100.0, 3000.0, 300.0);
        let hpf = sanitize_f32(inputs.hpf_hz, 20.0, 500.0, 30.0);
        let timer_mult = sanitize_f32(inputs.timer_fade_mult, 0.0, 1.0, 1.0);
        let wake_prog = sanitize_f32(inputs.wake_progress, 0.0, 1.0, 0.0);

        self.binaural.band = inputs.binaural_band;
        self.binaural.intensity = sanitize_f32(inputs.binaural_intensity, 0.0, 1.0, 0.0);
        self.binaural.delivery_mode = inputs.delivery_mode;

        self.nature.soundscape = inputs.nature_sound;
        self.nature.volume = sanitize_f32(inputs.nature_volume, 0.0, 1.0, 0.0);

        let descent_prog = if inputs.sleep_descent_enabled {
            (inputs.session_elapsed_secs as f32 / 2700.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let descent_vol_mult = 1.0 - 0.15 * descent_prog;
        let descent_lpf_mult = 1.0 - 0.20 * descent_prog;

        let twopi = std::f32::consts::TAU;
        let eff_lpf = lpf * descent_lpf_mult;
        let lpf_alpha = (twopi * eff_lpf / self.sample_rate).clamp(0.015, 0.40);
        let hpf_alpha = (twopi * hpf / self.sample_rate).clamp(0.005, 0.30);

        // 1. Leaky integration produces bounded brown-like noise (pole = 1 / 1.02 < 1).
        let white_l = self.rng.next_f32();
        let white_r = self.rng.next_f32();
        self.last_l = brown_integrator_step(self.last_l, white_l);
        self.last_r = brown_integrator_step(self.last_r, white_r);

        let mut brown_l = self.last_l * 3.2;
        let mut brown_r = self.last_r * 3.2;

        // 2. Profile sculpting
        match inputs.profile {
            Profile::Deep => {
                self.lp_l += lpf_alpha * (brown_l - self.lp_l);
                self.lp_r += lpf_alpha * (brown_r - self.lp_r);
                brown_l = self.lp_l * 1.4;
                brown_r = self.lp_r * 1.4;
            }
            Profile::Ocean => {
                Self::wrap_phase(&mut self.ocean_phase_1, self.ocean_step_1);
                Self::wrap_phase(&mut self.ocean_phase_2, self.ocean_step_2);
                let wave_mod = 0.72
                    + 0.28 * (0.65 * self.ocean_phase_1.sin() + 0.35 * self.ocean_phase_2.sin());
                brown_l *= wave_mod;
                brown_r *= wave_mod;
            }
            Profile::Delta => {
                Self::wrap_phase(&mut self.delta_phase_1, self.delta_step_1);
                Self::wrap_phase(&mut self.delta_phase_2, self.delta_step_2);
                Self::wrap_phase(&mut self.delta_phase_3, self.delta_step_3);
                let mod_factor = 0.84
                    + 0.16
                        * (0.50 * self.delta_phase_1.sin()
                            + 0.32 * self.delta_phase_2.sin()
                            + 0.18 * self.delta_phase_3.sin());
                self.lp_l += lpf_alpha * 0.85 * (brown_l - self.lp_l);
                self.lp_r += lpf_alpha * 0.85 * (brown_r - self.lp_r);
                brown_l = (self.lp_l * 1.35) * mod_factor;
                brown_r = (self.lp_r * 1.35) * mod_factor;
            }
            Profile::Pure => {}
        }

        // 3. One-pole high-pass filter
        self.hp_l += hpf_alpha * (brown_l - self.hp_l);
        self.hp_r += hpf_alpha * (brown_r - self.hp_r);
        brown_l -= self.hp_l;
        brown_r -= self.hp_r;

        // 4. Ten-band one-pole difference EQ
        let mut shaped_l = 0.0f32;
        let mut shaped_r = 0.0f32;
        for b in 0..10 {
            let alpha = self.eq_alphas[b];
            self.eq_state_l[b] += alpha * (brown_l - self.eq_state_l[b]);
            self.eq_state_r[b] += alpha * (brown_r - self.eq_state_r[b]);

            let band_l = if b == 0 {
                self.eq_state_l[0]
            } else {
                self.eq_state_l[b] - self.eq_state_l[b - 1]
            };
            let band_r = if b == 0 {
                self.eq_state_r[0]
            } else {
                self.eq_state_r[b] - self.eq_state_r[b - 1]
            };

            let mut gain = sanitize_f32(inputs.eq_gains[b], 0.0, 2.5, 1.0);
            if inputs.transient_shield_enabled && b <= 2 {
                gain = (gain * 1.25).min(2.5);
            }
            shaped_l += band_l * gain;
            shaped_r += band_r * gain;
        }
        brown_l = shaped_l * 0.9;
        brown_r = shaped_r * 0.9;

        // 5. Optional beat tones & nature layer
        let (bin_l, bin_r) = self.binaural.process_sample();
        let (nat_l, nat_r) = self.nature.process_sample();

        // 6. Optional morning wake soundscape synthesis
        let white_mix_l = white_l * 0.30 * wake_prog;
        let white_mix_r = white_r * 0.30 * wake_prog;
        let (raw_music_l, raw_music_r) = if wake_prog > 0.001 {
            self.synth_wake_music(inputs.wake_sound)
        } else {
            (0.0, 0.0)
        };
        self.music_lp_l += self.music_lpf_alpha * (raw_music_l - self.music_lp_l);
        self.music_lp_r += self.music_lpf_alpha * (raw_music_r - self.music_lp_r);

        let base_gain = self.main_fade * timer_mult * vol * descent_vol_mult;
        let brown_gain = (1.0 - wake_prog * 0.7) * base_gain;
        let music_gain = wake_prog * self.main_fade * vol;

        let mut final_l = brown_l * brown_gain
            + white_mix_l * base_gain
            + self.music_lp_l * music_gain
            + (bin_l + nat_l) * base_gain;
        let mut final_r = brown_r * brown_gain
            + white_mix_r * base_gain
            + self.music_lp_r * music_gain
            + (bin_r + nat_r) * base_gain;

        if !final_l.is_finite() || !final_r.is_finite() {
            self.reset_filters();
            return (0.0, 0.0);
        }

        // 7. Full-scale tanh soft limiter: strictly bounded in [-0.95, +0.95].
        final_l = soft_limit(final_l);
        final_r = soft_limit(final_r);

        (final_l, final_r)
    }

    fn synth_wake_music(&mut self, sound: WakeSoundscape) -> (f32, f32) {
        let twopi = std::f32::consts::TAU;
        Self::wrap_phase(&mut self.lfo_phase, twopi * 0.06 / self.sample_rate);
        Self::wrap_phase(&mut self.lfo2_phase, twopi * 0.15 / self.sample_rate);

        let breath_swell = 0.5 + 0.5 * self.lfo_phase.sin();
        let vibrato = self.lfo2_phase.sin() * 0.4;

        match sound {
            WakeSoundscape::GregorianChant => {
                Self::wrap_phase(
                    &mut self.choir_p1,
                    twopi * (72.0 + vibrato * 0.3) / self.sample_rate,
                );
                Self::wrap_phase(
                    &mut self.choir_p2,
                    twopi * (108.0 + vibrato * 0.4) / self.sample_rate,
                );
                Self::wrap_phase(
                    &mut self.choir_p3,
                    twopi * (144.0 + vibrato * 0.5) / self.sample_rate,
                );
                Self::wrap_phase(
                    &mut self.choir_p4,
                    twopi * (216.0 + vibrato * 0.6) / self.sample_rate,
                );

                let voice = (self.choir_p1.sin() * 0.45
                    + self.choir_p2.sin() * 0.35
                    + self.choir_p3.sin() * 0.25
                    + self.choir_p4.sin() * 0.15)
                    * (0.6 + 0.4 * breath_swell);
                (voice * 0.7, voice * 0.7)
            }
            WakeSoundscape::BlissfulEther => {
                self.harp_timer += 1.0;
                if self.harp_timer > self.sample_rate * 3.5 {
                    self.harp_timer = 0.0;
                    self.harp_chord_idx = (self.harp_chord_idx + 1) % 4;
                }
                let chord = match self.harp_chord_idx {
                    0 => [256.0, 320.0, 384.0],
                    1 => [216.0, 270.0, 324.0],
                    2 => [288.0, 360.0, 432.0],
                    _ => [240.0, 300.0, 360.0],
                };
                Self::wrap_phase(&mut self.harp_p1, twopi * chord[0] / self.sample_rate);
                Self::wrap_phase(&mut self.harp_p2, twopi * chord[1] / self.sample_rate);
                Self::wrap_phase(&mut self.harp_p3, twopi * chord[2] / self.sample_rate);

                let pad = (self.harp_p1.sin() * 0.4
                    + self.harp_p2.sin() * 0.35
                    + self.harp_p3.sin() * 0.25)
                    * breath_swell;
                (pad * 0.6, pad * 0.6)
            }
            WakeSoundscape::CelestialSingingBowl => {
                Self::wrap_phase(&mut self.choir_p1, twopi * 432.0 / self.sample_rate);
                Self::wrap_phase(
                    &mut self.choir_p2,
                    twopi * (432.0 * 2.76) / self.sample_rate,
                );
                Self::wrap_phase(
                    &mut self.choir_p3,
                    twopi * (432.0 * 5.40) / self.sample_rate,
                );

                let beat = (self.lfo2_phase * 2.0).sin() * 0.15;
                let bowl = (self.choir_p1.sin() * (0.50 + beat)
                    + self.choir_p2.sin() * 0.15
                    + self.choir_p3.sin() * 0.05)
                    * (0.7 + 0.3 * breath_swell);
                (bowl * 0.65, bowl * 0.65)
            }
            WakeSoundscape::GoldenChimes => {
                self.chime_timer += 1.0;
                if self.chime_timer > self.sample_rate * 0.35 {
                    self.chime_timer = 0.0;
                    self.chime_step_idx = (self.chime_step_idx + 1) % 6;
                }
                const PENTATONIC: [f32; 6] = [329.63, 415.30, 493.88, 554.37, 659.25, 830.61];
                let freq = PENTATONIC[self.chime_step_idx % PENTATONIC.len()];
                Self::wrap_phase(&mut self.chime_phase, twopi * freq / self.sample_rate);

                let decay = (-4.0 * (self.chime_timer / (self.sample_rate * 0.35))).exp();
                let tri = (2.0 / std::f32::consts::PI) * self.chime_phase.sin().asin();
                let tone = (0.7 * self.chime_phase.sin() + 0.3 * tri) * decay * 0.45;
                let pan = (self.chime_step_idx as f32 / 5.0) * 0.6 - 0.3;
                (tone * (0.5 - pan), tone * (0.5 + pan))
            }
        }
    }
}

/// Lock-free atomic parameter bank shared between the UI thread and the
/// real-time audio callback.
///
/// `is_playing` uses `Release`/`Acquire` so playback transitions establish a
/// happens-before edge with preceding parameter updates. Independent scalar
/// controls use `Relaxed` because each is stored as a self-contained sanitized
/// bit pattern.
pub struct AudioParams {
    /// Playback run flag (`Release` on write, `Acquire` on read).
    pub is_playing: Arc<AtomicBool>,
    /// Sanitized `volume` stored via `f32::to_bits`.
    pub volume_bits: Arc<AtomicU32>,
    /// Sanitized `lpf_hz` stored via `f32::to_bits`.
    pub lpf_bits: Arc<AtomicU32>,
    /// Sanitized `hpf_hz` stored via `f32::to_bits`.
    pub hpf_bits: Arc<AtomicU32>,
    /// Encoded `Profile` variant.
    pub profile_code: Arc<AtomicU8>,
    /// Sleep-timer fade multiplier in `[0.0, 1.0]`.
    pub fade_mult_bits: Arc<AtomicU32>,
    /// Encoded `WakeSoundscape` variant.
    pub wake_sound_code: Arc<AtomicU8>,
    /// Morning alarm ramp progress in `[0.0, 1.0]`.
    pub wake_progress_bits: Arc<AtomicU32>,
    /// Ten-band linear EQ gains stored via `f32::to_bits`.
    pub eq_gains_bits: [Arc<AtomicU32>; 10],
    /// Encoded `BrainwaveBand` variant.
    pub binaural_band_code: Arc<AtomicU8>,
    /// Beat-tone mix level in `[0.0, 1.0]`.
    pub binaural_intensity_bits: Arc<AtomicU32>,
    /// Encoded `AcousticDeliveryMode` variant.
    pub delivery_mode_code: Arc<AtomicU8>,
    /// Encoded `NatureSoundscape` variant.
    pub nature_sound_code: Arc<AtomicU8>,
    /// Ambient texture mix level in `[0.0, 1.0]`.
    pub nature_volume_bits: Arc<AtomicU32>,
    /// Whether the 45-minute fall-asleep taper is enabled.
    pub sleep_descent_enabled: Arc<AtomicBool>,
    /// Elapsed seconds in the current playback session.
    pub session_elapsed_secs: Arc<AtomicU32>,
    /// Whether the subtle low-end cushion EQ boost is enabled.
    pub transient_shield_enabled: Arc<AtomicBool>,
}

impl Default for AudioParams {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioParams {
    /// Creates a silent default parameter bank matching [`Profile::Deep`].
    pub fn new() -> Self {
        let eq_gains_bits = DEFAULT_EQ_GAINS.map(|g| Arc::new(AtomicU32::new(g.to_bits())));

        Self {
            is_playing: Arc::new(AtomicBool::new(false)),
            volume_bits: Arc::new(AtomicU32::new(0.75f32.to_bits())),
            lpf_bits: Arc::new(AtomicU32::new(300.0f32.to_bits())),
            hpf_bits: Arc::new(AtomicU32::new(30.0f32.to_bits())),
            profile_code: Arc::new(AtomicU8::new(Profile::Deep.to_u8())),
            fade_mult_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            wake_sound_code: Arc::new(AtomicU8::new(WakeSoundscape::GregorianChant.to_u8())),
            wake_progress_bits: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            eq_gains_bits,
            binaural_band_code: Arc::new(AtomicU8::new(BrainwaveBand::Off.to_u8())),
            binaural_intensity_bits: Arc::new(AtomicU32::new(0.25f32.to_bits())),
            delivery_mode_code: Arc::new(AtomicU8::new(AcousticDeliveryMode::Headphones.to_u8())),
            nature_sound_code: Arc::new(AtomicU8::new(NatureSoundscape::RainOnWindow.to_u8())),
            nature_volume_bits: Arc::new(AtomicU32::new(0.20f32.to_bits())),
            sleep_descent_enabled: Arc::new(AtomicBool::new(true)),
            session_elapsed_secs: Arc::new(AtomicU32::new(0)),
            transient_shield_enabled: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Starts or stops playback (`Release` ordering).
    pub fn set_playing(&self, playing: bool) {
        self.is_playing.store(playing, Ordering::Release);
    }

    /// Returns whether playback is active (`Acquire` ordering).
    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::Acquire)
    }

    /// Sets master output gain, sanitized to `[0.0, 1.0]`.
    pub fn set_volume(&self, vol: f32) {
        self.volume_bits.store(
            sanitize_f32(vol, 0.0, 1.0, 0.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    /// Sets low-pass cutoff frequency, sanitized to `[100.0, 3000.0]` Hz.
    pub fn set_lpf(&self, hz: f32) {
        self.lpf_bits.store(
            sanitize_f32(hz, 100.0, 3000.0, 300.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    /// Sets high-pass cutoff frequency, sanitized to `[20.0, 500.0]` Hz.
    pub fn set_hpf(&self, hz: f32) {
        self.hpf_bits.store(
            sanitize_f32(hz, 20.0, 500.0, 30.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    /// Sets the active noise profile.
    pub fn set_profile(&self, prof: Profile) {
        self.profile_code.store(prof.to_u8(), Ordering::Relaxed);
    }

    /// Sets the sleep-timer fade multiplier, sanitized to `[0.0, 1.0]`.
    pub fn set_fade_mult(&self, mult: f32) {
        self.fade_mult_bits.store(
            sanitize_f32(mult, 0.0, 1.0, 1.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    /// Sets the morning wake soundscape.
    pub fn set_wake_sound(&self, sound: WakeSoundscape) {
        self.wake_sound_code.store(sound.to_u8(), Ordering::Relaxed);
    }

    /// Sets the morning wake ramp progress, sanitized to `[0.0, 1.0]`.
    pub fn set_wake_progress(&self, prog: f32) {
        self.wake_progress_bits.store(
            sanitize_f32(prog, 0.0, 1.0, 0.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    /// Sets linear gain for EQ band `0..10`, sanitized to `[0.0, 2.5]`.
    pub fn set_eq_gain(&self, band: usize, gain: f32) {
        if let Some(slot) = self.eq_gains_bits.get(band) {
            slot.store(
                sanitize_f32(gain, 0.0, 2.5, 1.0).to_bits(),
                Ordering::Relaxed,
            );
        }
    }

    /// Sets the optional beat-tone preset.
    pub fn set_binaural_band(&self, band: BrainwaveBand) {
        self.binaural_band_code
            .store(band.to_u8(), Ordering::Relaxed);
    }

    /// Sets the optional beat-tone mix level, sanitized to `[0.0, 1.0]`.
    pub fn set_binaural_intensity(&self, intensity: f32) {
        self.binaural_intensity_bits.store(
            sanitize_f32(intensity, 0.0, 1.0, 0.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    /// Sets headphone vs speaker routing for optional beat tones.
    pub fn set_delivery_mode(&self, mode: AcousticDeliveryMode) {
        self.delivery_mode_code
            .store(mode.to_u8(), Ordering::Relaxed);
    }

    /// Sets the optional ambient nature layer.
    pub fn set_nature_sound(&self, sound: NatureSoundscape) {
        self.nature_sound_code
            .store(sound.to_u8(), Ordering::Relaxed);
    }

    /// Sets ambient nature mix level, sanitized to `[0.0, 1.0]`.
    pub fn set_nature_volume(&self, vol: f32) {
        self.nature_volume_bits.store(
            sanitize_f32(vol, 0.0, 1.0, 0.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    /// Enables or disables the 45-minute fall-asleep volume/LPF taper.
    pub fn set_sleep_descent_enabled(&self, enabled: bool) {
        self.sleep_descent_enabled.store(enabled, Ordering::Relaxed);
    }

    /// Updates elapsed session duration used by the fall-asleep taper.
    pub fn set_session_elapsed_secs(&self, secs: u32) {
        self.session_elapsed_secs.store(secs, Ordering::Relaxed);
    }

    /// Applies every audio-relevant preference from `s` into atomic slots.
    pub fn apply_settings(&self, s: &crate::settings::AppSettings) {
        self.set_volume(s.volume);
        self.set_lpf(s.lpf);
        self.set_hpf(s.hpf);
        self.set_profile(Profile::from_u8(s.profile_code));
        for (b, &g) in s.eq_gains.iter().enumerate() {
            self.set_eq_gain(b, g);
        }
        self.set_binaural_band(BrainwaveBand::from_u8(s.binaural_band_code));
        self.set_binaural_intensity(s.binaural_intensity);
        self.set_delivery_mode(AcousticDeliveryMode::from_u8(s.delivery_mode_code));
        self.set_nature_sound(NatureSoundscape::from_u8(s.nature_sound_code));
        self.set_nature_volume(s.nature_volume);
        self.set_wake_sound(WakeSoundscape::from_u8(s.wake_sound_code));
        self.set_sleep_descent_enabled(s.sleep_descent_enabled);
        self.set_transient_shield_enabled(s.transient_shield_enabled);
    }

    /// Enables or disables the subtle low-end cushion EQ boost.
    pub fn set_transient_shield_enabled(&self, enabled: bool) {
        self.transient_shield_enabled
            .store(enabled, Ordering::Relaxed);
    }

    fn snapshot(&self) -> DspInputs {
        let mut eq_gains = [1.0f32; 10];
        for (dst, slot) in eq_gains.iter_mut().zip(self.eq_gains_bits.iter()) {
            *dst = f32::from_bits(slot.load(Ordering::Relaxed));
        }

        DspInputs {
            playing: self.is_playing.load(Ordering::Acquire),
            volume: f32::from_bits(self.volume_bits.load(Ordering::Relaxed)),
            lpf_hz: f32::from_bits(self.lpf_bits.load(Ordering::Relaxed)),
            hpf_hz: f32::from_bits(self.hpf_bits.load(Ordering::Relaxed)),
            profile: Profile::from_u8(self.profile_code.load(Ordering::Relaxed)),
            timer_fade_mult: f32::from_bits(self.fade_mult_bits.load(Ordering::Relaxed)),
            wake_sound: WakeSoundscape::from_u8(self.wake_sound_code.load(Ordering::Relaxed)),
            wake_progress: f32::from_bits(self.wake_progress_bits.load(Ordering::Relaxed)),
            eq_gains,
            binaural_band: BrainwaveBand::from_u8(self.binaural_band_code.load(Ordering::Relaxed)),
            binaural_intensity: f32::from_bits(
                self.binaural_intensity_bits.load(Ordering::Relaxed),
            ),
            delivery_mode: AcousticDeliveryMode::from_u8(
                self.delivery_mode_code.load(Ordering::Relaxed),
            ),
            nature_sound: NatureSoundscape::from_u8(self.nature_sound_code.load(Ordering::Relaxed)),
            nature_volume: f32::from_bits(self.nature_volume_bits.load(Ordering::Relaxed)),
            sleep_descent_enabled: self.sleep_descent_enabled.load(Ordering::Relaxed),
            session_elapsed_secs: self.session_elapsed_secs.load(Ordering::Relaxed),
            transient_shield_enabled: self.transient_shield_enabled.load(Ordering::Relaxed),
        }
    }

    fn clone_handles(&self) -> Self {
        Self {
            is_playing: Arc::clone(&self.is_playing),
            volume_bits: Arc::clone(&self.volume_bits),
            lpf_bits: Arc::clone(&self.lpf_bits),
            hpf_bits: Arc::clone(&self.hpf_bits),
            profile_code: Arc::clone(&self.profile_code),
            fade_mult_bits: Arc::clone(&self.fade_mult_bits),
            wake_sound_code: Arc::clone(&self.wake_sound_code),
            wake_progress_bits: Arc::clone(&self.wake_progress_bits),
            eq_gains_bits: std::array::from_fn(|i| Arc::clone(&self.eq_gains_bits[i])),
            binaural_band_code: Arc::clone(&self.binaural_band_code),
            binaural_intensity_bits: Arc::clone(&self.binaural_intensity_bits),
            delivery_mode_code: Arc::clone(&self.delivery_mode_code),
            nature_sound_code: Arc::clone(&self.nature_sound_code),
            nature_volume_bits: Arc::clone(&self.nature_volume_bits),
            sleep_descent_enabled: Arc::clone(&self.sleep_descent_enabled),
            session_elapsed_secs: Arc::clone(&self.session_elapsed_secs),
            transient_shield_enabled: Arc::clone(&self.transient_shield_enabled),
        }
    }
}

/// Output-only host audio stream bound to [`DspKernel`] via [`cpal`].
pub struct AudioEngine {
    _stream: cpal::Stream,
    /// Shared lock-free parameter handles read by the real-time callback.
    pub params: AudioParams,
}

impl AudioEngine {
    /// Opens the default output audio device and starts playback in silence.
    pub fn new() -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "No default audio output device available".to_string())?;

        let config = device
            .default_output_config()
            .map_err(|e| format!("Failed to get default audio output configuration: {e}"))?;

        let sample_rate = config.sample_rate() as f32;
        let channels = (config.channels() as usize).max(1);

        let params = AudioParams::new();
        let callback_params = params.clone_handles();
        let mut kernel = DspKernel::new(sample_rate);

        let stream = device
            .build_output_stream(
                config.into(),
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let inputs = callback_params.snapshot();
                    for chunk in data.chunks_mut(channels) {
                        let (l, r) = kernel.next_frame(&inputs);
                        if channels == 1 {
                            let mono = (l + r) * 0.5;
                            if let Some(slot) = chunk.first_mut() {
                                *slot = mono;
                            }
                        } else {
                            for (ch, sample) in chunk.iter_mut().enumerate() {
                                *sample = if ch % 2 == 0 { l } else { r };
                            }
                        }
                    }
                },
                move |err| {
                    eprintln!("Audio output stream error: {err}");
                },
                None,
            )
            .map_err(|e| format!("Failed to build audio output stream: {e}"))?;

        stream
            .play()
            .map_err(|e| format!("Failed to start audio playback stream: {e}"))?;

        Ok(Self {
            _stream: stream,
            params,
        })
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn proof_brown_integrator_bibo_stable() {
        let prev: f32 = kani::any();
        let white: f32 = kani::any();
        let out = brown_integrator_step(prev, white);
        assert!(out.is_finite());
        assert!(out >= -1.0 && out <= 1.0);
    }

    #[kani::proof]
    fn proof_clamp_output_ceiling_strict_bounds() {
        let shaped: f32 = kani::any();
        let out = clamp_output_ceiling(shaped);
        assert!(out.is_finite());
        assert!(out >= -LIMITER_CEILING && out <= LIMITER_CEILING);
    }
}
