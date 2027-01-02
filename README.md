![Warm illustration of a quiet bedroom at night, with soft sound waves drifting from a bedside laptop toward a made bed under moonlight](docs/images/readme-hero.webp)

# BrownNoise Sleep Aid

Some nights the room is simply too quiet, and every small house sound — a fridge hum, a passing car, a partner turning over — lands at full volume. This app fills that silence with a steady, low brown noise you generate on your own machine, so the night sounds even and unremarkable and sleep has a chance to arrive. No account, no streaming, and nothing leaves the computer.

**Status as of 2027-01-02:** Active. Latest release is version 4.1.0, published as a GitHub Release on 1 January 2027. The crate is named `brown_noise_rust` (library `brown_noise_core`); earlier drafts of this file called the project "BrownNoiseGenerator," which is not the repository or product name.

A small, offline, safe-Rust desktop app that generates continuous brown-like noise, gentle ambient textures, and bedtime-routine timers locally on macOS and Linux. In this document, "safe Rust" means the code forbids `unsafe` blocks — Rust's opt-out of its memory-safety checks — entirely.

It is designed as a focused, reusable showcase of first-principles desktop security: zero `unsafe` code, zero network client, zero shell execution, zero microphone access, lock-free real-time audio synthesis, and machine-verified safety invariants.

> **Important:** This app is a sound and bedtime-routine utility. It is **not** clinically validated and does not diagnose, treat, or monitor any sleep disorder or measure brain activity, breathing, heart rate, or sleep stages. See [docs/SCIENCE.md](docs/SCIENCE.md).

## At a Glance

| Property | Status |
| :--- | :--- |
| **Security model** | `#![forbid(unsafe_code)]`, zero network/HTTP/TLS/shell/mic, no auto-updater |
| **Verification** | `9/9` Kani `0.69.0` symbolic proofs in CI, `23` tests, `100k`-frame DSP fuzzing |
| **Supply chain** | `cargo audit --deny warnings`, `cargo deny`, Dependabot, 40-hex SHA-pinned CI |
| **Footprint** | ~`6.1 MB` stripped native binary, path-sanitized (`--remap-path-prefix`) |
| **Platforms** | macOS (`arm64` + `x86_64` Universal 2) & Linux (`x86_64`) |
| **Update path** | Manual GitHub Releases with `SHA256SUMS.txt` + build provenance attestations |

## Features

- **Local sound synthesis:** Continuous brown-like noise via a bounded leaky integrator, low-pass/high-pass filters, and a 10-band EQ (`31.25 Hz`–`16 kHz`). No audio loops or downloaded samples.
- **Ambient textures:** Optional synthesized rain, ocean surf, forest breeze, and distant thunder.
- **Optional sleep tones:** Stereo beat tones for headphones or amplitude-modulated tones for speakers (`1.5`, `5.0`, `7.83`, and `10.0 Hz`). These are sound settings, not brain-state measurements.
- **Sleep timer & wake-at-time mode:** Choose a fixed duration (`6h`, `7.5h`, `9h`, or slider), drag to the rightmost **No Stop** notch to play continuously, or pick an exact wake-up time with automatic countdown.
- **Gentle morning alarm:** Optional synthesized wake soundscape that ramps in over 90 seconds before the configured time.
- **Bedtime pacing guides:** Fixed visual timing cues (`4-7-8`, Box `4-4-4-4`, and `5.5 s / 5.5 s`). Nothing physiological is measured.
- **Dim themes & OLED bedside clock:** Seven dark low-brightness palettes, including **Pure OLED True Black**, plus a dimmed clock mode toggled with `Esc` or `B`.
- **Keyboard shortcuts:** `Space` to play/stop; `Esc` or `B` to toggle night mode.
- **Local session notes:** Optional app-usage durations and self-reported `1–7` rest ratings saved only to your user config directory.

## Overnight Setup (Silence System Chimes)

To keep system alerts, emails, and notification chimes from waking you while brown noise is playing:

- **macOS:** Open **Control Center → Focus → Sleep** (or **Do Not Disturb**) and set it to stay on **Until [your wake time]**.
- **Linux:** Enable **Do Not Disturb** in your desktop notification panel (GNOME, KDE, etc.) for the night.

This app intentionally does **not** request OS Automation or Accessibility permissions to change system Focus or Do Not Disturb settings on your behalf.

## Security & Privacy Highlights

- **100% safe Rust:** `#![forbid(unsafe_code)]`, `missing_docs`, and `unreachable_pub` enforced on both the library (`brown_noise_core`) and binary (`brown_noise_rust`).
- **Offline by design:** No HTTP/TLS library, no telemetry, no auto-updater, no remote patching, and no `std::process::Command` shell calls. Scientific citation links open in your default browser only when clicked.
- **Zero microphone or camera access:** Audio I/O uses `cpal` strictly for output playback.
- **Lock-free, bounded DSP:** The real-time audio callback allocates no heap memory, acquires no locks, sanitizes every floating-point parameter against `NaN`/`±Inf`, and limits output strictly within `[-0.95, +0.95]` full scale.
- **Safe local persistence:** Configuration and history files use Unix `(dev, ino)` TOCTOU checks, `Read::take(max_bytes + 1)` bounded reads (`1 MiB` / `10 MiB`), symlinked parent rejection, and atomic `0600` writes with parent directory fsync.
- **Supply-chain checks:** Enforced via `cargo audit`, `cargo deny` (advisories, yanked crates, license allowlist, banned network/TLS/async crates, crates.io-only sources), and 40-hex SHA-pinned GitHub Actions.

See [SECURITY.md](SECURITY.md), [docs/FORMAL_VERIFICATION.md](docs/FORMAL_VERIFICATION.md), and [docs/SECURE_RUST_BLUEPRINT.md](docs/SECURE_RUST_BLUEPRINT.md) for full details and honest limits.

## Quick Start (Build from Source)

Requires Rust `1.95+`, Cargo, and native platform build tools (Xcode Command Line Tools on macOS; ALSA/X11/Wayland dev packages on Linux).

```sh
git clone https://github.com/RoRoRangler/BrownNoise_SleepAid.git
cd BrownNoise_SleepAid

# Build and run the optimized release binary
cargo run --release --locked
```

## Verification Gates

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo test --locked
cargo kani --lib --output-format terse
cargo audit --deny warnings
cargo deny check advisories bans licenses sources
python3 scripts/render_research.py --check
bash -n build_dmg.sh
```

## Updating Safely

This app intentionally contains no auto-updater. See [docs/UPDATING.md](docs/UPDATING.md) for checksum verification, provenance attestation, rebuilding from source, and maintainer dependency triage.

## Documentation

- [Secure Rust Blueprint](docs/SECURE_RUST_BLUEPRINT.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Formal Verification & Safety Invariants](docs/FORMAL_VERIFICATION.md)
- [Research, Frequencies & Limits](docs/SCIENCE.md)
- [Build & Packaging](docs/BUILD.md)
- [Updating & Maintenance](docs/UPDATING.md)
- [Security Policy](SECURITY.md)
- [Support](SUPPORT.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

## License

Released under the [MIT License](LICENSE).
