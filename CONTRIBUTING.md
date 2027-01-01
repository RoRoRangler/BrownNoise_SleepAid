# Contributing

Thank you for helping keep BrownNoiseGenerator small, offline, verifiable, and safe.

## Design Principles

- **Offline & minimal:** Do not add network clients, telemetry, auto-updaters, or shell invocations.
- **Safe Rust only:** `#![forbid(unsafe_code)]` is required. Avoid `unwrap()`, `expect()`, and `panic!()` in production code.
- **Pure DSP boundary:** Keep audio synthesis lock-free, allocation-free, finite, and bounded within `[-0.95, +0.95]`.
- **Evidence discipline:** Any scientific reference must be added to `research/evidence.json` (never edit `docs/SCIENCE.md` directly) and verified against its primary source. Distinguish implemented behavior from studied interventions.
- **No personal or machine-specific data:** Keep paths, emails, and environment assumptions out of commits, docs, and assets.

## Required Checks Before Opening a PR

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

## Licensing

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
