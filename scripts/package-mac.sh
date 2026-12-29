#!/bin/sh
# Build Titan.app, the zip used by the updater and a disk image.
# SIGN_IDENTITY="Developer ID Application: …" signs for distribution. NOTARY_PROFILE names a
# `notarytool store-credentials` profile. Without them the app is signed
# for this Mac only, with a certificate from local-signing.sh.
set -eu
cd "$(dirname "$0")/.."
[ "$(uname -m)" = arm64 ] || { echo "Build on an Apple Silicon Mac" >&2; exit 1; }

# The oldest macOS the window and the notch run on. Info.plist says the same.
export MACOSX_DEPLOYMENT_TARGET=26.0
cargo build --locked --release -p buadive-app --bin buadive
release="${CARGO_TARGET_DIR:-target}/release"
version=$("$release/buadive" --version | cut -d' ' -f2)
stage="$release/macos"
app="$stage/Titan.app"
rm -rf "$stage"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$release/buadive" "$app/Contents/MacOS/buadive"

# The icon is made of layers, which macOS turns into glass in every appearance.
xcrun actool assets/Titan.icon --compile "$app/Contents/Resources" --app-icon Titan --platform macosx \
    --minimum-deployment-target 26.0 --output-partial-info-plist "$stage/icon.plist" >/dev/null

sed "s/@VERSION@/$version/g" scripts/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

# The hardened runtime is required for notarization. The entitlements allow the microphone and
# the voice libraries, which are downloaded after installation.
if [ -n "${SIGN_IDENTITY:-}" ]; then
    codesign --force --timestamp --options runtime --entitlements scripts/entitlements.plist --sign "$SIGN_IDENTITY" "$app"
else
    codesign --force --options runtime --entitlements scripts/entitlements.plist \
        --keychain "$PWD/.toolchain/signing/buadive.keychain-db" --sign "$(scripts/local-signing.sh)" "$app"
fi
codesign --verify --strict "$app"

zip="$release/Titan-macOS-arm64.zip"
dmg="$release/Titan-macOS-arm64.dmg"
rm -f "$zip" "$dmg"
if [ -n "${NOTARY_PROFILE:-}" ]; then
    ditto -c -k --keepParent "$app" "$stage/notarize.zip"
    xcrun notarytool submit "$stage/notarize.zip" --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple "$app"
fi
ditto -c -k --keepParent "$app" "$zip"
mkdir "$stage/dmg"
ditto "$app" "$stage/dmg/Titan.app"
ln -s /Applications "$stage/dmg/Applications"
hdiutil create -quiet -volname "Titan" -srcfolder "$stage/dmg" -format UDZO "$dmg"
shasum -a 256 "$zip" "$dmg"
