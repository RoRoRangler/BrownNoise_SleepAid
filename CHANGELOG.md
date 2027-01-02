# Changelog

All notable changes to BrownNoise Sleep Aid are documented in this file.

## [4.1.0] - 2026-12-30

Initial open-source release.

### Security & Verification
- Safe Rust throughout: `#![forbid(unsafe_code)]`, `missing_docs`, and `unreachable_pub` enforced on both crates; `clippy::unwrap_used`, `clippy::expect_used`, and `clippy::panic` denied in production code; zero dead code.
- Offline by design: no network client, telemetry, auto-updater, remote patching, audio input capture, or shell execution; `eframe/links` (`webbrowser`) trust boundary explicitly documented and tested.
- Lock-free, allocation-free `DspKernel` with extracted pure `brown_integrator_step`, `clamp_output_ceiling`, and `soft_limit` primitives, full `NaN`/`±Inf` sanitization, and a strict `±0.95` full-scale output limiter.
- Hardened local persistence (`src/storage.rs`) with macOS and Linux XDG paths, Unix `(dev, ino)` TOCTOU checks, `Read::take(max_bytes + 1)` bounded reads, symlinked parent directory rejection, and atomic `0600` writes with directory fsync.
- Supply-chain enforcement via hardened `deny.toml` bans (incl. `async-std`, `smol`, `hyper-util`, `tonic`, `h2`, `tungstenite`, `quinn`, `rustls-webpki`), `cargo audit --deny warnings`, Dependabot, and SHA-pinned CI, Security Audit, Formal Verification, and Release workflows with least-privilege token permissions and dependency review.
- Path-remapped release builds (`--remap-path-prefix`) verified free of builder home paths in compiled binaries.
- **9 machine-verified Kani `0.69.0` proof harnesses** run continuously in CI (`.github/workflows/formal-verification.yml`), 100k-frame deterministic DSP fuzzing, adversarial `f32` matrices, exhaustive clock/alarm bounds tests, and static containment & CI SHA-pinning tests.
- Reusable architecture and maintenance docs: `docs/SECURE_RUST_BLUEPRINT.md` and `docs/UPDATING.md`.

### Features
- Continuous brown-like noise with low-pass/high-pass filters, 4 presets, and an interactive 10-band tone curve.
- Synthesized ambient textures (rain, ocean surf, forest breeze, distant thunder) and optional beat tones (headphones or speakers).
- Sleep timer with duration presets or exact wake-up time, optional 45-minute fall-asleep taper, and gentle morning alarm.
- Fixed visual breathing guides, 7 dark low-brightness themes including Pure OLED True Black, and dimmed bedside clock mode (`Esc`/`B`).
- Local app-session notes and self-reported `1–7` ratings, with embedded peer-reviewed research context (`research/evidence.json` → `docs/SCIENCE.md`).
