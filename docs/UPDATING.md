# Updating & Long-Term Maintenance

BrownNoiseGenerator intentionally has **no auto-updater**, no background network polling, and no remote patching mechanism. Updates are always explicit and verifiable.

## For Users

### Option A: Download a Verified Release

1. Download the release archive (`BrownNoiseGenerator_Universal.dmg` for macOS, or `BrownNoiseGenerator-<tag>-linux-x86_64.tar.gz` for Linux) and `SHA256SUMS.txt` from **GitHub Releases**.
2. Verify the SHA-256 checksum:
   ```sh
   shasum -a 256 -c SHA256SUMS.txt   # macOS
   sha256sum -c SHA256SUMS.txt       # Linux
   ```
3. Optionally verify GitHub build provenance (requires `gh` CLI):
   ```sh
   gh attestation verify <downloaded-file> --repo RoRoRangler/BrownNoise_SleepAid
   ```
4. Replace the old app bundle or binary. Existing local settings and history files are preserved automatically:
   - macOS: `~/Library/Application Support/BrownNoiseStudio/`
   - Linux: `$XDG_CONFIG_HOME/brown-noise-generator/` (or `~/.config/brown-noise-generator/`)

### Option B: Rebuild from Source

```sh
git fetch --tags
git checkout vX.Y.Z
RUSTFLAGS="--remap-path-prefix=$PWD=/src --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$HOME=/builder" \
  cargo build --release --locked
```

> **Backward compatibility:** Unknown fields from older `settings.json` files are ignored cleanly. Older `sleep_history.json` entries without provenance are preserved on disk as `LegacyUnknown` and excluded from summaries.

---

## For Maintainers & Forks

### Routine Dependency Maintenance

- Dependabot opens weekly PRs for Cargo crates and GitHub Actions (`.github/dependabot.yml`).
- Never bypass `deny.toml` bans without a documented threat-model review.
- When updating GitHub Actions, pin to the full **40-hex-character commit SHA** (enforced automatically by `tests/formal_verification.rs`).

### Responding to a Vulnerable or Compromised Dependency

1. Run `cargo audit --deny warnings` and `cargo deny check advisories bans licenses sources`.
2. Check if the crate is actually needed (`cargo tree -i <crate>`). Prefer removing features or replacing the crate over adding advisory ignores.
3. Update `Cargo.lock`, run the full verification suite below, and cut a patch release.
4. Keep `deny.toml` updated with banned crates for any retired dependency (e.g. `chrono`, `rand`) so it cannot return transitively.

### Required Release Verification Checklist

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo test --locked
cargo kani --lib
cargo audit --deny warnings
cargo deny check advisories bans licenses sources
python3 scripts/render_research.py --check
bash -n build_dmg.sh
```

Then:

1. Bump `version` in `Cargo.toml`, update `CHANGELOG.md` and `CITATION.cff`, and commit on `main`.
2. Wait for all three CI workflows (`CI`, `Security Audit`, and `Formal Verification`) to pass.
3. Push tag `vX.Y.Z`. `.github/workflows/release.yml` builds path-sanitized macOS Universal DMG and Linux x86_64 tarball artifacts, verifies no runner home paths exist in the binaries, generates `SHA256SUMS.txt`, attaches build provenance attestations, and publishes the GitHub Release.
