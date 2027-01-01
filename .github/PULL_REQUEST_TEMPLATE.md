## Summary

## Checklist
- [ ] No `unsafe` code, network clients, telemetry, or shell calls added.
- [ ] Production code contains no `unwrap()`, `expect()`, or `panic!()`.
- [ ] `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` pass.
- [ ] `cargo audit` and `cargo deny check` pass.
- [ ] `python3 scripts/render_research.py --check` passes (if `research/evidence.json` changed).
- [ ] No personal paths, credentials, or device-specific information included.
