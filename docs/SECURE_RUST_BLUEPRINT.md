# Secure Rust Blueprint

This repository is structured as a minimal, reproducible reference for building offline, safety-minded desktop utilities in Rust. You can copy these patterns into other small tools where a small attack surface, honest verification, and low maintenance matter more than feature sprawl.

## 1. Minimize the Attack Surface First

Memory safety does not protect against logic bugs, compromised dependencies, or unnecessary capabilities. Reduce what the application is *able* to do:

- **Offline by design:** Omit HTTP/TLS clients, telemetry, and auto-updaters. Use `deny.toml` to prevent them from entering the dependency graph accidentally.
- **Zero subprocesses:** Do not call `std::process::Command` or invoke shells.
- **Least hardware access:** Open audio strictly for output playback (`cpal` output stream only); declare zero microphone/camera permissions in the macOS bundle.
- **Explicit link trust boundary:** This app enables `eframe`'s `links` feature (`webbrowser`) solely so users can click allowlisted HTTPS citations (`PubMed` / `NHLBI`) in the Help view. No URL is fetched or opened automatically; a headless test asserts zero `OpenUrl` commands are emitted on render. If a project needs zero external browser launches, omit the `links` feature entirely.

## 2. Compiler & Lint Guardrails

Configure strict lints at the manifest level (`Cargo.toml`) so violations fail CI automatically:

```toml
[lints.rust]
unsafe_code = "forbid"
missing_docs = "warn"
unreachable_pub = "warn"
unexpected_cfgs = { level = "warn", check-cfg = ['cfg(kani)'] }

[lints.clippy]
all = { level = "warn", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
```

- Enforce `#![forbid(unsafe_code)]` at the root of both library (`src/lib.rs`) and binary (`src/main.rs`).
- Always pass `--locked` in CI and release scripts so `Cargo.lock` cannot drift silently.
- Apply `--remap-path-prefix` during release builds so builder paths are never embedded inside panic strings in compiled binaries, and verify the output binary with `strings`.
- Keep internal binary items `pub(crate)` or private so dead code and accidental exports are caught early.

## 3. Functional Core, Imperative Shell

Isolate every security-critical calculation from OS I/O, GUI toolkits, and audio drivers:

- **Pure DSP primitives:** `brown_integrator_step`, `soft_limit`, and `DspKernel` depend on zero OS APIs or `cpal`.
- **Sanitization gateway:** Check `val.is_finite()` *before* `val.clamp(min, max)` because `f32::NAN.clamp(a, b)` evaluates to `NaN` in IEEE 754 / Rust.
- **Lock-free handoff:** Pass UI state into real-time audio callbacks exclusively via atomics (`Release`/`Acquire` for `is_playing` run transitions; `Relaxed` for independent sanitized scalar values). Zero mutexes, zero `RwLock`, zero heap allocations in the callback.
- **Pure time arithmetic:** Clock wrap, alarm windowing, and bedtime offsets live in pure functions (`calculate_mins_until_time`, `calculate_secs_to_alarm`, `calculate_wake_progress`, `calculate_ideal_bedtime`) with clamped inputs so arithmetic cannot overflow or panic.

## 4. Verification Pyramid

Layer complementary checks, and be honest about what each layer actually proves:

1. **Static & compiler invariants:** `#![forbid(unsafe_code)]`, clippy panic bans, `missing_docs`, `unreachable_pub`, plus tests in `tests/formal_verification.rs` scanning `src/` for forbidden APIs (`Command`, `std::net`, `RwLock`, `/tmp/`) and verifying every external GitHub Action is pinned to a 40-hex commit SHA.
2. **Symbolic model checking (`Kani`):** Prove invariants over *all* possible inputs (including `NaN`, `±Inf`, subnormals, and boundary integers) on pure functions under `#[cfg(kani)]`. See [FORMAL_VERIFICATION.md](FORMAL_VERIFICATION.md) for the exact harnesses verified in CI.
3. **Adversarial boundary tests:** Feed exhaustive matrices of `NaN`, `±Inf`, `MIN`, `MAX`, subnormals, and signed zeros through stateful engines and settings sanitizers.
4. **Deterministic fuzzing:** Run a seeded, reproducible 100,000-frame fuzz loop over `DspKernel::next_frame` asserting finite output within `[-0.95, +0.95]`.
5. **OS & filesystem containment tests:** Test symlink rejection, directory rejection, exact byte-size limits, `0600` file permissions, and symlinked parent directory rejection.

## 5. Safe Local Persistence Pattern

In `src/storage.rs`:

- Reject empty or relative `HOME` / `XDG_CONFIG_HOME` paths (never fall back to the current working directory).
- On read: check `symlink_metadata` (reject symlinks/non-files/oversized), open the file, verify `file.metadata()` is a regular file, compare `(dev, ino)` on Unix to catch swaps (TOCTOU), and read through `file.take(max_bytes + 1)` so memory usage is bounded even during concurrent appends.
- On write: reject symlinked parent directories, ensure `0700` directory mode, create a unique sibling temp file with `create_new(true)` and `0600` mode, `sync_all()`, atomically `rename()`, and best-effort fsync the parent directory.

## 6. Supply-Chain & CI Defense-in-Depth

- **`deny.toml`:** Deny yanked crates, wildcards, unknown registries/git sources, HTTP/TLS/async-runtime crates, and unapproved licenses.
- **Automated scanning:** Run `cargo audit --deny warnings` and `cargo deny check` on every push, PR, and weekly schedule, plus `actions/dependency-review-action` on PRs.
- **Least-privilege CI:** Set top-level `permissions: {}` on every workflow, grant minimal per-job permissions, set `persist-credentials: false` on every checkout, add `timeout-minutes` and `concurrency` cancellation, and pin all actions to 40-hex commit SHAs.
- **Provenance & integrity:** Generate `SHA256SUMS.txt` and GitHub build provenance attestations in `.github/workflows/release.yml`.

## 7. Unattended 3–5 Year Risk Outlook

If a small offline desktop app sits unmaintained for several years, what actually ages?

| Risk Area | Why It Ages | Mitigation Already Built In |
| :--- | :--- | :--- |
| Transitive crate CVEs | Old lockfiles eventually miss upstream fixes | Minimal dependency set (6 direct crates); zero network parsers, HTTP/TLS stacks, or remote data ingestion |
| OS audio/windowing API shifts | macOS/Linux windowing or CoreAudio deprecations | Isolated behind `eframe`/`cpal`; pure `brown_noise_core` logic remains portable |
| Binary signing / Gatekeeper | Ad-hoc macOS signatures require user opt-in | Documented clearly; full reproducible source build path stays available with `--locked` |
| File format drift | Future versions add or retire settings keys | `AppSettings` ignores unknown fields; `SessionOrigin::LegacyUnknown` preserves old records safely |
| Supply-chain takeover of a dependency | Maintainer compromise on crates.io | `Cargo.lock` pinning, `deny.toml` bans, weekly `cargo audit`, and no auto-updater to push silently |
| Hearing safety | Digital limits cannot cap speaker SPL | Explicit safe-listening notice; soft limiter prevents digital clipping (`±0.95`) |
