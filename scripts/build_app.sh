#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
APP_BUNDLE="$DIST_DIR/LinkHarbor.app"
CONTENTS_DIR="$APP_BUNDLE/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RES_DIR="$CONTENTS_DIR/Resources"

echo "1) Syncing C FFI header..."
cp "$ROOT_DIR/rust-core/include/linkharbor_core.h" "$ROOT_DIR/macos-app/CLangBridge/linkharbor_core.h"

echo "2) Building Rust core engine & MCP server (release, macOS 14.0+ target)..."
MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --offline --release --manifest-path "$ROOT_DIR/rust-core/Cargo.toml"

echo "3) Ensuring macOS AppIcon.icns..."
if [[ ! -f "$ROOT_DIR/macos-app/Resources/AppIcon.icns" ]]; then
  ICONSET_DIR="/tmp/LinkHarbor-build.iconset"
  rm -rf "$ICONSET_DIR"
  swift -module-cache-path /tmp/swift-module-cache "$ROOT_DIR/scripts/generate_icon.swift" "$ROOT_DIR/macos-app/Resources/AppIcon.icns" || true
  if [[ ! -f "$ROOT_DIR/macos-app/Resources/AppIcon.icns" ]]; then
    LATEST_ICONSET="$(ls -dt /tmp/LinkHarbor-*.iconset | head -n1)"
    python3 - "$LATEST_ICONSET" "$ROOT_DIR/macos-app/Resources/AppIcon.icns" <<'PY'
import os, struct, sys
d, out_path = sys.argv[1], sys.argv[2]
mapping = [
    ('icp4', 'icon_16x16.png'), ('icp5', 'icon_32x32.png'),
    ('icp6', 'icon_32x32@2x.png'), ('ic07', 'icon_128x128.png'),
    ('ic08', 'icon_256x256.png'), ('ic09', 'icon_512x512.png'),
    ('ic10', 'icon_512x512@2x.png'), ('ic11', 'icon_16x16@2x.png'),
    ('ic12', 'icon_32x32@2x.png'), ('ic13', 'icon_128x128@2x.png'),
    ('ic14', 'icon_256x256@2x.png'),
]
chunks = bytearray()
for tag, fname in mapping:
    data = open(os.path.join(d, fname), 'rb').read()
    chunks += tag.encode('ascii') + struct.pack('>I', len(data) + 8) + data
out = b'icns' + struct.pack('>I', len(chunks) + 8) + chunks
open(out_path, 'wb').write(out)
PY
  fi
fi

echo "4) Compiling SwiftUI macOS binary (release)..."
SDK_PATH=""
if [[ -d "/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk" ]]; then
  SDK_PATH="/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk"
else
  SDK_PATH="$(xcrun --show-sdk-path)"
fi

mkdir -p "$DIST_DIR"
swiftc \
  -sdk "$SDK_PATH" \
  -module-cache-path /tmp/swift-module-cache-26 \
  -target arm64-apple-macosx14.0 \
  -O \
  -I "$ROOT_DIR/macos-app/CLangBridge" \
  -L "$ROOT_DIR/rust-core/target/release" \
  -llinkharbor_core \
  -lresolv -liconv -lc++ \
  -framework Security -framework CoreFoundation -framework SystemConfiguration \
  -framework StoreKit -framework UserNotifications -framework AppKit -framework SwiftUI -framework WebKit -framework Network -framework QuickLookUI \
  -o "$DIST_DIR/LinkHarbor-bin" \
  "$ROOT_DIR"/macos-app/Sources/LinkHarbor/*.swift \
  "$ROOT_DIR"/macos-app/Sources/LinkHarbor/*/*.swift

echo "5) Assembling LinkHarbor.app bundle..."
rm -rf "$APP_BUNDLE"
HELPERS_DIR="$CONTENTS_DIR/Helpers"
mkdir -p "$MACOS_DIR" "$HELPERS_DIR" "$RES_DIR/en.lproj" "$RES_DIR/fa.lproj" "$RES_DIR/zh-Hans.lproj" "$RES_DIR/de.lproj" "$RES_DIR/fr.lproj"

mv "$DIST_DIR/LinkHarbor-bin" "$MACOS_DIR/LinkHarbor"
chmod +x "$MACOS_DIR/LinkHarbor"

# Bundle `unar` helper inside Contents/Helpers with sandbox-inheritance entitlements
UNAR_SRC=""
if [[ -f "/opt/homebrew/bin/unar" ]]; then
  UNAR_SRC="/opt/homebrew/bin/unar"
elif [[ -f "/usr/local/bin/unar" ]]; then
  UNAR_SRC="/usr/local/bin/unar"
fi
if [[ -n "$UNAR_SRC" ]]; then
  echo "   Bundling unar helper from $UNAR_SRC..."
  cp -L "$UNAR_SRC" "$HELPERS_DIR/unar"
  chmod +x "$HELPERS_DIR/unar"
fi

MCP_BIN="$ROOT_DIR/rust-core/target/release/linkharbor-mcp"
if [[ -f "$MCP_BIN" ]]; then
  echo "   Bundling linkharbor-mcp helper..."
  cp "$MCP_BIN" "$HELPERS_DIR/linkharbor-mcp"
  chmod +x "$HELPERS_DIR/linkharbor-mcp"
fi

cp "$ROOT_DIR/macos-app/Resources/Info.plist" "$CONTENTS_DIR/Info.plist"
cp "$ROOT_DIR/macos-app/Resources/PrivacyInfo.xcprivacy" "$RES_DIR/PrivacyInfo.xcprivacy"
cp "$ROOT_DIR/macos-app/Resources/THIRD_PARTY_NOTICES.txt" "$RES_DIR/THIRD_PARTY_NOTICES.txt"
cp "$ROOT_DIR/macos-app/Resources/AppIcon.icns" "$RES_DIR/AppIcon.icns"
cp "$ROOT_DIR/macos-app/Resources/en.lproj/Localizable.strings" "$RES_DIR/en.lproj/Localizable.strings"
cp "$ROOT_DIR/macos-app/Resources/fa.lproj/Localizable.strings" "$RES_DIR/fa.lproj/Localizable.strings"
cp "$ROOT_DIR/macos-app/Resources/zh-Hans.lproj/Localizable.strings" "$RES_DIR/zh-Hans.lproj/Localizable.strings"
cp "$ROOT_DIR/macos-app/Resources/de.lproj/Localizable.strings" "$RES_DIR/de.lproj/Localizable.strings"
cp "$ROOT_DIR/macos-app/Resources/fr.lproj/Localizable.strings" "$RES_DIR/fr.lproj/Localizable.strings"
printf "APPL????" > "$CONTENTS_DIR/PkgInfo"

echo "6) Signing helpers and app bundle (App Sandbox)..."
# Sign `unar` with sandbox-inherit (launched by LinkHarbor.app).
# Sign `linkharbor-mcp` standalone (launched directly over stdio by Claude / Antigravity / Codex).
if [[ -f "$HELPERS_DIR/unar" ]]; then
  codesign --force --sign - \
    --entitlements "$ROOT_DIR/macos-app/Resources/Helper.entitlements" \
    "$HELPERS_DIR/unar"
fi
if [[ -f "$HELPERS_DIR/linkharbor-mcp" ]]; then
  codesign --force --sign - "$HELPERS_DIR/linkharbor-mcp"
fi
codesign --force --sign - \
  --entitlements "$ROOT_DIR/macos-app/Resources/LinkHarbor.entitlements" \
  "$APP_BUNDLE"

echo "Built successfully: $APP_BUNDLE"
