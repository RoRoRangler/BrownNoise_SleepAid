//! Fixed visual timing guides and a separate ambient animation.
//!
//! No physiological sensing or breath detection is performed.

use crate::settings::sanitize_f32;

/// Visual pacing guide mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreathingTechnique {
    /// 40-second decorative animation; not a breathing instruction.
    NaturalCycle,
    /// Inhale 4s, hold 7s, exhale 8s (`19 s` cycle).
    Relaxing478,
    /// Inhale 4s, hold 4s, exhale 4s, hold 4s (`16 s` cycle).
    BoxBreathing,
    /// Inhale 5.5s, exhale 5.5s (`11 s` cycle ≈ `5.45/min`).
    CoherentHRV,
}

impl BreathingTechnique {
    /// Plain-language display label for UI controls.
    pub fn title(&self) -> &'static str {
        match self {
            Self::NaturalCycle => "Ambient Flow (Not a Breathing Pace)",
            Self::Relaxing478 => "4-7-8 Timing Guide",
            Self::BoxBreathing => "Box Breathing (4-4-4-4)",
            Self::CoherentHRV => "5.5s In / 5.5s Out",
        }
    }

    /// Short description shown as hover help text.
    pub fn description(&self) -> &'static str {
        match self {
            Self::NaturalCycle => {
                "40-second visual cycle. Breathe normally; do not follow its pace."
            }
            Self::Relaxing478 => "Inhale 4s • Hold 7s • Exhale 8s; only if comfortable.",
            Self::BoxBreathing => "Inhale 4s • Hold 4s • Exhale 4s • Hold 4s",
            Self::CoherentHRV => "11-second cycle ≈ 5.45 breaths/min; no HRV measurement.",
        }
    }

    /// Full cycle length in seconds (always strictly positive and finite).
    pub fn total_cycle_seconds(&self) -> f32 {
        match self {
            Self::NaturalCycle => 40.0,
            Self::Relaxing478 => 19.0,  // 4 + 7 + 8
            Self::BoxBreathing => 16.0, // 4 + 4 + 4 + 4
            Self::CoherentHRV => 11.0,  // 5.5 + 5.5
        }
    }

    /// Decodes a persisted settings code, defaulting unknown values to `NaturalCycle`.
    pub fn from_u8(code: u8) -> Self {
        match code {
            1 => Self::Relaxing478,
            2 => Self::BoxBreathing,
            3 => Self::CoherentHRV,
            _ => Self::NaturalCycle,
        }
    }

    /// Encodes the guide as a stable persisted settings code.
    pub fn to_u8(self) -> u8 {
        match self {
            Self::NaturalCycle => 0,
            Self::Relaxing478 => 1,
            Self::BoxBreathing => 2,
            Self::CoherentHRV => 3,
        }
    }
}

/// Pure animation state machine for visual pacing cues.
pub struct BreathingGuideState {
    /// Active timing guide mode.
    pub technique: BreathingTechnique,
    /// Elapsed seconds within the current cycle, always in `[0.0, total_cycle_seconds()]`.
    pub elapsed_in_cycle: f32,
    /// Current human-readable phase label.
    pub current_phase_label: &'static str,
    /// Normalized visual scale in `[0.0, 1.0]`.
    pub expansion_factor: f32,
}

impl Default for BreathingGuideState {
    fn default() -> Self {
        Self::new()
    }
}

impl BreathingGuideState {
    /// Creates a new state starting in `NaturalCycle` at `0.0 s`.
    pub fn new() -> Self {
        Self {
            technique: BreathingTechnique::NaturalCycle,
            elapsed_in_cycle: 0.0,
            current_phase_label: "Ambient Flow — Breathe Normally",
            expansion_factor: 0.5,
        }
    }

    /// Advances the cycle by `dt` seconds (sanitized to `[0.0, 10.0]`).
    ///
    /// Guarantees `elapsed_in_cycle` stays finite in `[0.0, total_cycle]` and
    /// `expansion_factor` stays finite in `[0.0, 1.0]` for all `f32` inputs.
    pub fn update(&mut self, dt: f32) {
        let total_cycle = self.technique.total_cycle_seconds();
        let dt = sanitize_f32(dt, 0.0, 10.0, 0.0);
        let base = sanitize_f32(self.elapsed_in_cycle, 0.0, total_cycle, 0.0);
        let next = (base + dt) % total_cycle;
        self.elapsed_in_cycle = sanitize_f32(next, 0.0, total_cycle, 0.0);

        // Half-cosine easing (`0.5 - 0.5 * cos(norm * PI)`) avoids abrupt linear corners.
        match self.technique {
            BreathingTechnique::NaturalCycle => {
                let norm = self.elapsed_in_cycle / total_cycle;
                self.expansion_factor =
                    (0.5 - 0.5 * (norm * std::f32::consts::TAU).cos()).clamp(0.0, 1.0);
                self.current_phase_label = if (norm * std::f32::consts::TAU).sin() > 0.0 {
                    "Ambient Rise — Breathe Normally"
                } else {
                    "Ambient Fall — Breathe Normally"
                };
            }
            BreathingTechnique::Relaxing478 => {
                let t = self.elapsed_in_cycle;
                if t < 4.0 {
                    self.current_phase_label = "Inhale through Nose (4s)";
                    let norm = (t / 4.0).clamp(0.0, 1.0);
                    self.expansion_factor =
                        (0.5 - 0.5 * (norm * std::f32::consts::PI).cos()).clamp(0.0, 1.0);
                } else if t < 11.0 {
                    self.current_phase_label = "Hold Breath (7s)";
                    self.expansion_factor = 1.0;
                } else {
                    self.current_phase_label = "Whoosh Exhale through Mouth (8s)";
                    let norm = ((t - 11.0) / 8.0).clamp(0.0, 1.0);
                    self.expansion_factor =
                        (0.5 + 0.5 * (norm * std::f32::consts::PI).cos()).clamp(0.0, 1.0);
                }
            }
            BreathingTechnique::BoxBreathing => {
                let t = self.elapsed_in_cycle;
                if t < 4.0 {
                    self.current_phase_label = "Inhale (4s)";
                    let norm = (t / 4.0).clamp(0.0, 1.0);
                    self.expansion_factor =
                        (0.5 - 0.5 * (norm * std::f32::consts::PI).cos()).clamp(0.0, 1.0);
                } else if t < 8.0 {
                    self.current_phase_label = "Hold Full (4s)";
                    self.expansion_factor = 1.0;
                } else if t < 12.0 {
                    self.current_phase_label = "Exhale (4s)";
                    let norm = ((t - 8.0) / 4.0).clamp(0.0, 1.0);
                    self.expansion_factor =
                        (0.5 + 0.5 * (norm * std::f32::consts::PI).cos()).clamp(0.0, 1.0);
                } else {
                    self.current_phase_label = "Hold Empty (4s)";
                    self.expansion_factor = 0.0;
                }
            }
            BreathingTechnique::CoherentHRV => {
                let t = self.elapsed_in_cycle;
                if t < 5.5 {
                    self.current_phase_label = "Inhale Slowly (5.5s)";
                    let norm = (t / 5.5).clamp(0.0, 1.0);
                    self.expansion_factor =
                        (0.5 - 0.5 * (norm * std::f32::consts::PI).cos()).clamp(0.0, 1.0);
                } else {
                    self.current_phase_label = "Exhale Smoothly (5.5s)";
                    let norm = ((t - 5.5) / 5.5).clamp(0.0, 1.0);
                    self.expansion_factor =
                        (0.5 + 0.5 * (norm * std::f32::consts::PI).cos()).clamp(0.0, 1.0);
                }
            }
        }
        self.expansion_factor = sanitize_f32(self.expansion_factor, 0.0, 1.0, 0.5);
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn proof_breathing_guide_bounded_and_finite() {
        let code: u8 = kani::any();
        let elapsed: f32 = kani::any();
        let dt: f32 = kani::any();

        let technique = BreathingTechnique::from_u8(code);
        let total = technique.total_cycle_seconds();
        let mut guide = BreathingGuideState {
            technique,
            elapsed_in_cycle: elapsed,
            current_phase_label: "",
            expansion_factor: 0.5,
        };
        guide.update(dt);

        assert!(guide.elapsed_in_cycle.is_finite());
        assert!(guide.elapsed_in_cycle >= 0.0 && guide.elapsed_in_cycle <= total);
        assert!(guide.expansion_factor.is_finite());
        assert!(guide.expansion_factor >= 0.0 && guide.expansion_factor <= 1.0);
    }
}
