//! Optional 10-band sound-shaping EQ curves.
//!
//! These are sound-design starting points, not calibrated device or room
//! corrections. Enum identifiers are retained for saved settings compatibility.

/// Preset 10-band EQ curve identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcousticTargetProfile {
    /// Unity gain (`1.0`) across all ten bands.
    FlatReference,
    /// Boosted low end with modest upper-mid presence.
    AirPodsHarman,
    /// Reduced sub-bass with emphasized low-mid body.
    MacBookSpeakers,
    /// Gentle warm downward tilt toward high frequencies.
    AudiophileOpenBack,
    /// Dipped `125–250 Hz` region to reduce desk/nightstand resonance.
    NightstandBluetooth,
}

impl AcousticTargetProfile {
    /// Plain-language display label for UI controls.
    pub fn title(&self) -> &'static str {
        match self {
            Self::FlatReference => "Neutral EQ (Unity Gains)",
            Self::AirPodsHarman => "Bass & Presence",
            Self::MacBookSpeakers => "Low-Mid Emphasis",
            Self::AudiophileOpenBack => "Warm Roll-Off",
            Self::NightstandBluetooth => "Low-Mid Dip",
        }
    }

    /// Short description shown as hover help text.
    pub fn description(&self) -> &'static str {
        match self {
            Self::FlatReference => {
                "All ten EQ gains set to 1.0; other filters still shape the output."
            }
            Self::AirPodsHarman => {
                "Raises low bands and adds a small upper-mid emphasis; adjust to taste."
            }
            Self::MacBookSpeakers => "Emphasizes low-mid bands while reducing the lowest band.",
            Self::AudiophileOpenBack => {
                "Raises low bands and reduces upper bands; not a calibrated headphone correction."
            }
            Self::NightstandBluetooth => {
                "Reduces the 125Hz and 250Hz bands; room acoustics are not measured."
            }
        }
    }

    /// Returns the ten linear band gains (`31.25 Hz` to `16 kHz`).
    pub fn get_gains(&self) -> [f32; 10] {
        // Bands: [31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000 Hz]
        match self {
            Self::FlatReference => [1.0; 10],
            Self::AirPodsHarman => [1.45, 1.35, 1.15, 1.00, 0.95, 0.95, 1.10, 1.05, 0.90, 0.85],
            Self::MacBookSpeakers => [0.40, 1.80, 1.60, 1.25, 1.00, 0.95, 0.90, 0.85, 0.80, 0.75],
            Self::AudiophileOpenBack => {
                [1.30, 1.20, 1.10, 1.05, 1.00, 1.00, 0.95, 0.90, 0.85, 0.80]
            }
            Self::NightstandBluetooth => {
                [1.10, 1.05, 0.65, 0.70, 0.95, 1.00, 1.05, 1.00, 0.95, 0.90]
            }
        }
    }

    /// Decodes a persisted settings code, defaulting unknown values to `FlatReference`.
    pub fn from_u8(code: u8) -> Self {
        match code {
            1 => Self::AirPodsHarman,
            2 => Self::MacBookSpeakers,
            3 => Self::AudiophileOpenBack,
            4 => Self::NightstandBluetooth,
            _ => Self::FlatReference,
        }
    }

    /// Encodes the preset as a stable persisted settings code.
    pub fn to_u8(self) -> u8 {
        match self {
            Self::FlatReference => 0,
            Self::AirPodsHarman => 1,
            Self::MacBookSpeakers => 2,
            Self::AudiophileOpenBack => 3,
            Self::NightstandBluetooth => 4,
        }
    }
}
