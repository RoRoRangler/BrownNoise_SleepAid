#![forbid(unsafe_code)]

//! Offline brown-noise synthesis, optional beat tones, timing guides, and
//! local bedtime-routine utilities.
//!
//! All audio parameters cross into the real-time `cpal` callback exclusively
//! through lock-free atomics. The DSP kernel performs no heap allocations,
//! no locks, no file I/O, and guarantees strictly finite, bounded output.
//! See `docs/ARCHITECTURE.md`, `docs/FORMAL_VERIFICATION.md`, and
//! `docs/SCIENCE.md` for architecture, proofs, and evidence limits.

pub mod audio;
pub mod binaural;
pub mod breath_guide;
pub mod eq_presets;
pub mod nature;
pub mod science;
pub mod settings;
pub mod sleep_analytics;
pub mod storage;

pub use audio::*;
pub use binaural::*;
pub use breath_guide::*;
pub use eq_presets::*;
pub use nature::*;
pub use settings::*;
pub use sleep_analytics::*;
pub use storage::*;
