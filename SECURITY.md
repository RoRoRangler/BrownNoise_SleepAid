# Security Policy & Threat Model

This document describes the verified security properties, containment boundaries, supply-chain controls, and known limitations of **BrownNoiseGenerator**.

## Security Model

BrownNoiseGenerator is built to minimize attack surface so that playing background noise at night cannot compromise your system or privacy:

1. **Zero `unsafe` in First-Party Code**: Both `brown_noise_core` (`src/lib.rs`) and `brown_noise_rust` (`src/main.rs`) enforce `#![forbid(unsafe_code)]`, also enforced workspace-wide via `Cargo.toml` lints.
2. **No Panic Paths in Production**: `clippy::unwrap_used`, `clippy::expect_used`, and `clippy::panic` are denied across production code.
3. **Zero Network Client, Auto-Updater, or Shell Execution**: The application contains no HTTP/TLS client, no background update checker, no remote patch loader, and no `std::process::Command` invocation. `deny.toml` explicitly bans HTTP, TLS, and async-runtime crates from entering the desktop dependency graph.
4. **Zero Audio Input Access**: `cpal` is used strictly for audio output playback. No microphone, camera, or recording stream is requested or opened, and no audio-input permission is declared in the macOS app bundle.
5. **Lock-Free, Allocation-Free, Bounded DSP**: Parameters cross from the UI to the audio callback through atomics. `DspKernel` performs no heap allocations or locks per frame, sanitizes every float before clamping (rejecting `NaN` and `±Inf`), resets filter state on non-finite values, and bounds output strictly within `[-0.95, +0.95]` via a `tanh` soft limiter.
6. **Hardened Local Storage**:
   - macOS: `~/Library/Application Support/BrownNoiseStudio/`
   - Linux: `$XDG_CONFIG_HOME/brown-noise-generator/` (or `~/.config/brown-noise-generator/`)
   - Relative or empty `HOME` paths are rejected.
   - Reads reject symlinks, directories/non-regular files, and files exceeding `1 MiB` (settings) or `10 MiB` (session history); on Unix, `(dev, ino)` is compared between `symlink_metadata` and the opened file descriptor to catch TOCTOU swaps, and `Read::take(max_bytes + 1)` strictly bounds memory allocation.
   - Writes refuse symlinked parent directories, use a unique sibling temp file created with `create_new(true)` and `0600` permissions (parent directory `0700`), `sync_all()`, atomic `rename()`, and best-effort parent directory fsync on Unix.

## Supply-Chain Protection

The repository enforces automated dependency hygiene via:

- **`Cargo.lock` pinning** (`--locked` builds in CI, release, and `build_dmg.sh`).
- **`deny.toml`** enforcing:
  - zero yanked crates;
  - OSI-approved license allowlist (plus bundled UI font licenses `OFL-1.1` / `Ubuntu-font-1.0`);
  - explicit bans on HTTP/TLS/network clients (`reqwest`, `ureq`, `hyper`, `curl`, `openssl`, `rustls`, `native-tls`, etc.) and retired dependencies (`chrono`, `rand`);
  - `crates.io` as the sole allowed crate registry (no git or custom registries).
- **CI workflows** (`.github/workflows/security.yml` and `.github/dependabot.yml`) run `cargo audit` and `cargo deny check` on every PR, push to `main`, and weekly schedule. All GitHub Actions are pinned to full 40-character commit SHAs.

## Threat Model & Known Limits

- **In-scope:** memory safety bugs in first-party code, malformed local JSON files, symlink attacks in the config directory, numeric divergence/`NaN` poisoning in DSP filters, accidental addition of network/TLS/shell dependencies, and untrusted external research URLs.
- **Out-of-scope / Honest limits:**
  - Third-party crates and OS libraries (macOS CoreAudio/AppKit, Linux ALSA/Wayland/X11/OpenGL) contain native and `unsafe` code outside our first-party `#![forbid(unsafe_code)]` boundary.
  - Local JSON files are stored unencrypted (owner-only `0600` on Unix) and are accessible to other processes running as your user or included in OS backups.
  - External links inside the Scientific Sources section use `eframe`'s `links` feature (`webbrowser`) to open your system browser *only when clicked*. Only strict HTTPS PubMed/NHLBI URLs pass `Evidence::parse`; headless tests confirm zero `OpenUrl` commands are emitted on render.
  - Digital amplitude limits (`±0.95`) prevent digital clipping but cannot guarantee safe acoustic SPL at your ears.
  - macOS builds created by `build_dmg.sh` are ad-hoc signed unless signed and notarized with an Apple Developer ID.

## Updating Safely

There is no in-app auto-updater. See [docs/UPDATING.md](docs/UPDATING.md) for checksum and build-provenance verification, source rebuilds, and maintainer triage, and [docs/SECURE_RUST_BLUEPRINT.md](docs/SECURE_RUST_BLUEPRINT.md) for the reusable hardening pattern.

## Verification Commands

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo audit
cargo deny check
python3 scripts/render_research.py --check
```

## Reporting a Vulnerability

Please report security issues privately using **GitHub Security Advisories** on this repository (`Security → Advisories → Report a vulnerability`). Do not open public issues for sensitive security reports.
