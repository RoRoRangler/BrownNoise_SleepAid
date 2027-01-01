# Build & Packaging Guide

## Prerequisites

- **Rust `1.95+`** and Cargo (`rustup` or system toolchain)
- **Python 3** (for `scripts/render_research.py --check`)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`). For Universal 2 builds via `build_dmg.sh`, install both targets:
  ```sh
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  ```
- **Linux (Debian/Ubuntu):**
  ```sh
  sudo apt-get install -y libasound2-dev libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev pkg-config
  ```

## Source Build & Checks

```sh
# Strict formatting, lint, doc, test, and supply-chain gates
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked
cargo test --locked
cargo audit --deny warnings
cargo deny check advisories bans licenses sources
python3 scripts/render_research.py --check

# Optimized, path-sanitized release build for the current host
RUSTFLAGS="--remap-path-prefix=$PWD=/src --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$HOME=/builder" \
  cargo build --release --locked
```

## macOS Universal 2 DMG Packaging

```sh
bash -n build_dmg.sh
./build_dmg.sh
```

`build_dmg.sh`:
- reads the version directly from `Cargo.toml`;
- applies `--remap-path-prefix` flags (matching `.github/workflows/release.yml`) so host filesystem paths are not embedded in the compiled binary, and verifies the merged binary contains no `$HOME` string;
- compiles both `aarch64-apple-darwin` and `x86_64-apple-darwin` with `--release --locked`;
- merges them with `lipo` into `target/BrownNoiseGenerator.app` (with output-only audio and no input permissions);
- stages the DMG inside a temporary `mktemp -d` directory cleaned up via `trap`;
- applies ad-hoc signing (`codesign --force --deep --sign -`);
- writes `target/dist/BrownNoiseGenerator_Universal.dmg` and `target/dist/SHA256SUMS.txt`.

> **Note:** Official macOS Gatekeeper notarization requires a paid Apple Developer ID certificate and `notarytool`. Ad-hoc builds are suitable for local use and testing.

## Verifying a Downloaded Release

```sh
shasum -a 256 -c SHA256SUMS.txt   # macOS
sha256sum -c SHA256SUMS.txt       # Linux
```
