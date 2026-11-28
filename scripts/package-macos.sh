#!/usr/bin/env bash
# Builds dist/AI4WardMan.app, a zip for distribution and the update manifest.
#
#   scripts/package-macos.sh
#   CODESIGN_IDENTITY="Developer ID Application: …" DOWNLOAD_BASE_URL=https://… scripts/package-macos.sh
#
# Without CODESIGN_IDENTITY the app is ad-hoc signed: macOS then asks to grant
# Accessibility again after every rebuild/update.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(grep -m1 '^version' "$ROOT/Cargo.toml" | sed -E 's/.*"(.*)".*/\1/')"
DIST="$ROOT/dist"
APP="$DIST/AI4WardMan.app"
ZIP="$DIST/AI4WardMan-$VERSION.zip"
BASE_URL="${DOWNLOAD_BASE_URL:-https://example.com/ai4wardman/releases}"

cargo build --release -p ai4wardman-desktop --manifest-path "$ROOT/Cargo.toml"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$ROOT/target/release/ai4wardman" "$APP/Contents/MacOS/ai4wardman"
sed "s/__VERSION__/$VERSION/g" "$ROOT/packaging/macos/Info.plist" > "$APP/Contents/Info.plist"
codesign --force --deep --sign "${CODESIGN_IDENTITY:--}" "$APP"

rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"
SHA256="$(shasum -a 256 "$ZIP" | cut -d' ' -f1)"
cat > "$DIST/update.json" <<JSON
{
  "version": "$VERSION",
  "url": "$BASE_URL/AI4WardMan-$VERSION.zip",
  "sha256": "$SHA256"
}
JSON

echo "App:      $APP"
echo "Archive:  $ZIP"
echo "Manifest: $DIST/update.json (upload it next to the archive)"
