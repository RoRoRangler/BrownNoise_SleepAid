# Architecture

BrownNoiseGenerator separates its pure, verifiable DSP kernel from OS audio I/O, GUI rendering, and local persistence.

```
┌──────────────────────────────────────────────────────────────────────┐
│                         GUI Layer (src/main.rs)                      │
│     eframe / egui • Dark & OLED Themes • Timer • Alarm • Help        │
└───────────────────┬───────────────────────────────┬──────────────────┘
                    │ Lock-free atomics             │ Read-only static
                    │ (Acquire/Release + Relaxed)   │ JSON embed
                    ▼                               ▼
┌───────────────────────────────────────┐  ┌───────────────────────────┐
│   AudioEngine (src/audio.rs)          │  │ Evidence Engine           │
│   cpal output stream                  │  │ (src/science.rs)          │
│     └── DspKernel (pure, no cpal)     │  │   research/evidence.json  │
│           ├── Bounded brown noise     │  │   → docs/SCIENCE.md       │
│           ├── Profile & 10-band EQ    │  └───────────────────────────┘
│           ├── BinauralEngine          │
│           ├── NatureEngine            │
│           ├── Wake soundscape synth   │
│           └── tanh limiter (±0.95)    │
└───────────────────┬───────────────────┘
                    │ Output PCM only
                    ▼
        Host Audio Subsystem
   (CoreAudio on macOS, ALSA on Linux)

Local Persistence (src/storage.rs, src/settings.rs, src/sleep_analytics.rs):
  • macOS: ~/Library/Application Support/BrownNoiseStudio/{settings,sleep_history}.json
  • Linux: $XDG_CONFIG_HOME/brown-noise-generator/{settings,sleep_history}.json
  • Bounded symlink-safe reads, atomic 0600 writes, full numeric sanitization.
```

## Module Overview

| Module | Responsibility | External I/O |
| :--- | :--- | :--- |
| `src/audio.rs` | `DspKernel` (pure synthesis), `AudioParams` (atomics), `AudioEngine` (`cpal` output stream) | Output audio stream only |
| `src/binaural.rs` | Stereo beat tones and amplitude-modulated speaker tones | None |
| `src/nature.rs` | Procedural rain, ocean surf, forest breeze, and distant thunder | None |
| `src/breath_guide.rs` | Fixed timing cue state machine (`4-7-8`, Box, `5.5/5.5`, ambient flow) | None |
| `src/eq_presets.rs` | Optional 10-band EQ curve definitions | None |
| `src/settings.rs` | `sanitize_f32`, `AppSettings` validation, legacy-tolerant JSON serialization | Via `src/storage.rs` |
| `src/sleep_analytics.rs` | Pure time-wrap math, local app-session logs, self-reported ratings | Via `src/storage.rs` |
| `src/storage.rs` | Platform config path, symlink/size-bounded reads, atomic `0600` writes | Local user config dir only |
| `src/science.rs` | Schema-validated embedded research references and collapsible UI | None (browser opens only on click) |
| `src/main.rs` | Thin `eframe` UI consuming `brown_noise_core` | Windowing / graphics |

## Key Invariants

- **Zero `unsafe` & strict API hygiene:** `#![forbid(unsafe_code)]`, `missing_docs`, and `unreachable_pub` enforced on both crates; zero dead code or unused `AudioParams` slots.
- **Zero locks in audio:** The audio callback reads atomics (`Release`/`Acquire` on `is_playing`, `Relaxed` on independent sanitized scalars) and runs `DspKernel::next_frame` using pure `brown_integrator_step` and `clamp_output_ceiling` primitives with zero mutexes, zero `RwLock`, and zero heap allocations.
- **TOCTOU-safe persistence:** `storage::read_bounded_string` verifies `(dev, ino)` consistency on Unix and reads via `Read::take(max_bytes + 1)`; `storage::write_atomic_private` rejects symlinked parent directories and fsyncs temp file and parent directory.
- **Legacy compatibility:** Unknown fields in older `settings.json` files are ignored. Older `sleep_history.json` entries without provenance deserialize as `LegacyUnknown`, remain preserved on disk, and are excluded from summaries. `chrono`-formatted RFC-3339 timestamps with numeric offsets deserialize directly into `jiff::Timestamp`.
