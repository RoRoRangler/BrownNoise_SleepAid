#!/usr/bin/env bash
set -euo pipefail

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-12.0}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_NAME="BrownNoiseGenerator"
BIN_NAME="brown_noise_rust"
DMG_NAME="BrownNoiseGenerator_Universal.dmg"
APP_DIR="${SCRIPT_DIR}/target/${APP_NAME}.app"
UNIVERSAL_DIR="${SCRIPT_DIR}/target/universal"
UNIVERSAL_BIN="${UNIVERSAL_DIR}/${BIN_NAME}"
OUTPUT_DIR="${SCRIPT_DIR}/target/dist"

# Extract version directly from Cargo.toml
VERSION="$(awk -F'"' '/^version = / { print $2; exit }' "${SCRIPT_DIR}/Cargo.toml")"
if [[ -z "${VERSION}" ]]; then
    echo "Error: could not read version from Cargo.toml" >&2
    exit 1
fi

DMG_STAGING_DIR="$(mktemp -d "${TMPDIR:-/tmp}/brown_noise_dmg.XXXXXX")"
cleanup() {
    rm -rf "${DMG_STAGING_DIR}"
}
trap cleanup EXIT

cd "${SCRIPT_DIR}"

CARGO_HOME_DIR="${CARGO_HOME:-$HOME/.cargo}"
REMAP_FLAGS="--remap-path-prefix=${SCRIPT_DIR}=/src --remap-path-prefix=${CARGO_HOME_DIR}=/cargo --remap-path-prefix=${HOME}=/builder"
export RUSTFLAGS="${RUSTFLAGS:+${RUSTFLAGS} }${REMAP_FLAGS}"

echo "Building ${APP_NAME} v${VERSION} (Universal 2: arm64 + x86_64)..."
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin

echo "Merging slices with lipo..."
mkdir -p "${UNIVERSAL_DIR}" "${OUTPUT_DIR}"
lipo -create -output "${UNIVERSAL_BIN}" \
    "${SCRIPT_DIR}/target/aarch64-apple-darwin/release/${BIN_NAME}" \
    "${SCRIPT_DIR}/target/x86_64-apple-darwin/release/${BIN_NAME}"

file "${UNIVERSAL_BIN}"

if strings "${UNIVERSAL_BIN}" | grep -Fq "${HOME}"; then
    echo "Error: host home path detected in release binary!" >&2
    exit 1
fi

echo "Assembling macOS app bundle..."
rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"
cp "${UNIVERSAL_BIN}" "${APP_DIR}/Contents/MacOS/${BIN_NAME}"

if [[ -f "${SCRIPT_DIR}/assets/AppIcon.icns" ]]; then
    cp "${SCRIPT_DIR}/assets/AppIcon.icns" "${APP_DIR}/Contents/Resources/AppIcon.icns"
fi

cat << EOF > "${APP_DIR}/Contents/Info.plist"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>${BIN_NAME}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>org.brownnoisegenerator.app</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>${MACOSX_DEPLOYMENT_TARGET}</string>
    <key>LSUIElement</key>
    <false/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
    <key>NSSupportsAppNap</key>
    <false/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>NSHumanReadableCopyright</key>
    <string>Copyright (c) 2026 BrownNoiseGenerator Contributors. MIT License.</string>
</dict>
</plist>
EOF

echo "Applying ad-hoc code signature..."
xattr -cr "${APP_DIR}" 2>/dev/null || true
codesign --force --deep --sign - "${APP_DIR}"
codesign --verify --deep --strict "${APP_DIR}"

echo "Creating compressed DMG..."
cp -R "${APP_DIR}" "${DMG_STAGING_DIR}/"
ln -s /Applications "${DMG_STAGING_DIR}/Applications"
rm -f "${OUTPUT_DIR}/${DMG_NAME}"
hdiutil create -volname "${APP_NAME}" -srcfolder "${DMG_STAGING_DIR}" -ov -format UDZO "${OUTPUT_DIR}/${DMG_NAME}"

echo "Generating SHA256SUMS.txt..."
(cd "${OUTPUT_DIR}" && shasum -a 256 "${DMG_NAME}" > SHA256SUMS.txt)

echo "Done:"
echo "  App:      ${APP_DIR}"
echo "  DMG:      ${OUTPUT_DIR}/${DMG_NAME}"
echo "  Checksum: ${OUTPUT_DIR}/SHA256SUMS.txt"
