# Formal Verification & Safety Invariants

BrownNoiseGenerator isolates its security-critical logic—floating-point sanitization, bounded DSP primitives, breathing-guide state updates, clock/alarm wrap arithmetic, and research-link validation—into pure, side-effect-free Rust functions verified both symbolically and dynamically.

## Machine-Verified Kani Harnesses (`cargo kani --lib`)

Every harness below runs under **Kani `0.69.0`** locally and in CI (`.github/workflows/formal-verification.yml`).

| Module | Harness | Proven Property (All Possible Symbolic Inputs) |
| :--- | :--- | :--- |
| `src/settings.rs` | `proof_sanitize_f32_bounded_and_finite` | `sanitize_f32(x, 0.0, 1.0, 0.75)` is finite and in `[0.0, 1.0]` for all `x: f32` (incl. `NaN`, `±Inf`, subnormals) |
| `src/settings.rs` | `proof_settings_sanitized_invariants` | Every `AppSettings::sanitized()` field (including all 10 independently symbolic `eq_gains` slots) lies inside its safe domain |
| `src/audio.rs` | `proof_brown_integrator_bibo_stable` | `brown_integrator_step(prev, white)` (pole `1/1.02 ≈ 0.9804 < 1`) is finite and in `[-1.0, 1.0]` for all `prev, white: f32` |
| `src/audio.rs` | `proof_clamp_output_ceiling_strict_bounds` | `clamp_output_ceiling(shaped)` is finite and in `[-0.95, +0.95]` for all `shaped: f32` (even if an upstream waveshaper yields `NaN`/`±Inf`) |
| `src/breath_guide.rs` | `proof_breathing_guide_bounded_and_finite` | `BreathingGuideState::update(dt)` keeps `elapsed_in_cycle ∈ [0, total_cycle]` and `expansion_factor ∈ [0.0, 1.0]` for all `f32` |
| `src/sleep_analytics.rs` | `proof_mins_until_time_bounds` | `calculate_mins_until_time` ∈ `[1, 1440]` for all `u8` inputs |
| `src/sleep_analytics.rs` | `proof_secs_to_alarm_bounds` | `calculate_secs_to_alarm` ∈ `[-43200, 43200]` for all `u8` inputs |
| `src/sleep_analytics.rs` | `proof_wake_progress_bounds` | `calculate_wake_progress` returns `Some(p)` only with finite `p ∈ [0.0, 1.0]` for all `i64` inputs |
| `src/sleep_analytics.rs` | `proof_ideal_bedtime_bounds` | `calculate_ideal_bedtime` returns `h < 24, m < 60` for all inputs |

## Complementary Dynamic & Static Verification

| Domain | Invariant | Verification Mechanism |
| :--- | :--- | :--- |
| Memory safety | Zero `unsafe` blocks in all first-party code | `#![forbid(unsafe_code)]` + `[lints.rust]` |
| Panic freedom | No `unwrap()`, `expect()`, or `panic!()` in production paths | `[lints.clippy]` denied across `src/` |
| API docs & visibility | Zero `missing_docs`, zero `unreachable_pub`, clean rustdoc | `[lints.rust]` + `RUSTDOCFLAGS="-D warnings" cargo doc` |
| Full DSP pipeline | `soft_limit` and `DspKernel::next_frame` finite & `\|out\| ≤ 0.95` across all synths | Adversarial `f32` matrix + 100k-frame deterministic fuzz test in `tests/formal_verification.rs` |
| Storage isolation | Symlinks, directories, symlinked parent dirs, and oversized files (`max + 1`) rejected; Unix `(dev, ino)` TOCTOU check; atomic `0600` writes | Integration tests in `tests/formal_verification.rs` |
| Containment & CI pinning | No `unsafe`, `Command`, `std::net`, `RwLock`, `/tmp/`, or personal/internal strings; every external GitHub Action pinned to a 40-hex commit SHA | Static containment tests in `tests/formal_verification.rs` |
| Evidence integrity | All embedded URLs match strict HTTPS PubMed/NHLBI allowlist; zero duplicate IDs or dangling refs; zero `OpenUrl` on render | Schema & headless UI tests in `src/science.rs` + `scripts/render_research.py --check` |

## Compositional Boundary Note (Kani `0.69.0` & Foreign `libm`)

Kani `0.69.0` does **not** currently model foreign C `libm` calls such as `tanhf` and `asinf` (`model-checking/kani#2423`), and running CBMC over the entire multi-synthesizer `DspKernel::next_frame` loop exceeds practical solver bounds.

Rather than leaving unexecuted or failing harnesses, this repository decomposes the guarantee honestly:
1. Every non-`libm` safety boundary (`sanitize_f32`, `AppSettings::sanitized`, `brown_integrator_step`, `clamp_output_ceiling`, `BreathingGuideState::update`, and all clock/alarm math) is **symbolically proven** by Kani `0.69.0` in CI.
2. The `soft_limit` ceiling holds compositionally because its output passes through the Kani-proven `clamp_output_ceiling` gate regardless of `tanhf`'s result.
3. The full multi-synth `DspKernel::next_frame` (including `tanh`, `sin`, `cos`, `asin`, `exp`) is verified by adversarial `f32` matrices and a deterministic 100,000-frame fuzz test.

## Running Verification Locally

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

## Explicit Verification Limits

These checks verify first-party logic and mathematical boundaries, **not**:
- correctness or memory safety of third-party crates (`eframe`, `cpal`, `image`, `jiff`, etc.) or OS drivers;
- physical acoustic loudness (SPL) produced by user hardware;
- clinical or sleep-stage outcomes;
- compiler, OS kernel, or hardware microarchitectural faults.
