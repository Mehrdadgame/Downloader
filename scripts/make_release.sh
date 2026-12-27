#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${1:-1.0.0}"
ARCH="$(uname -m)"
DIST_DIR="$ROOT_DIR/dist"
APP_BUNDLE="$DIST_DIR/LinkHarbor.app"
DMG_STAGING="$DIST_DIR/dmg-staging"
DMG_OUT="$DIST_DIR/LinkHarbor-v${VERSION}-${ARCH}.dmg"
ZIP_OUT="$DIST_DIR/LinkHarbor-v${VERSION}-${ARCH}.zip"

bash "$ROOT_DIR/scripts/build_app.sh"

echo "7) Creating drag-to-Applications DMG..."
rm -rf "$DMG_STAGING" "$DMG_OUT" "$ZIP_OUT"
mkdir -p "$DMG_STAGING"
cp -R "$APP_BUNDLE" "$DMG_STAGING/LinkHarbor.app"
ln -s /Applications "$DMG_STAGING/Applications"

hdiutil create \
  -volname "LinkHarbor" \
  -srcfolder "$DMG_STAGING" \
  -ov \
  -format UDZO \
  "$DMG_OUT"

rm -rf "$DMG_STAGING"

echo "8) Creating ZIP archive..."
(cd "$DIST_DIR" && ditto -c -k --sequesterRsrc --keepParent "LinkHarbor.app" "$(basename "$ZIP_OUT")")

echo "9) SHA-256 checksums for GitHub Release notes:"
shasum -a 256 "$DMG_OUT" "$ZIP_OUT"
ls -lh "$DMG_OUT" "$ZIP_OUT"
