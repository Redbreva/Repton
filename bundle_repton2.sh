#!/bin/zsh
set -euo pipefail

cd "$(dirname "$0")"
cargo build --release --offline --bin bbc_repton2

NAME="Repton Two.app"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
WORK="$(mktemp -d)"
APP="$WORK/$NAME"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/bbc_repton2 "$APP/Contents/MacOS/bbc_repton2"
chmod +x "$APP/Contents/MacOS/bbc_repton2"

# Build multi-resolution macOS AppIcon2.icns from assets/AppIcon2.png
ICONSET="/tmp/bbc_repton2_icon_$$.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
python3 - "assets/AppIcon2.png" "$ICONSET" <<'PY'
import os, sys
from PIL import Image
src = Image.open(sys.argv[1]).convert("RGBA")
out_dir = sys.argv[2]
for sz in (16, 32, 128, 256, 512):
    src.resize((sz, sz), Image.Resampling.LANCZOS).save(os.path.join(out_dir, f"icon_{sz}x{sz}.png"))
    sz2 = sz * 2
    src.resize((sz2, sz2), Image.Resampling.LANCZOS).save(os.path.join(out_dir, f"icon_{sz}x{sz}@2x.png"))
PY
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
cp "$APP/Contents/Resources/AppIcon.icns" "assets/AppIcon2.icns"
rm -rf "$ICONSET"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key>
    <string>Repton Two</string>
    <key>CFBundleExecutable</key>
    <string>bbc_repton2</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>uk.co.superiorsoftware.repton2</string>
    <key>CFBundleName</key>
    <string>Repton Two</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST

printf 'APPL????' > "$APP/Contents/PkgInfo"
xattr -cr "$APP"
codesign --force --deep -s - "$APP"
codesign --verify --deep --strict "$APP"

rm -rf "$NAME"
ditto --norsrc --noextattr "$APP" "$NAME"
rm -rf "$WORK"
echo "Built $PWD/$NAME"
