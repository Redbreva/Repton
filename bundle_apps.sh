#!/bin/zsh
# Builds the Swift apps "Repton.app" and "Repton Two.app" outside iCloud Drive, in
#   ~/Developer/Builds/Repton/   (REPTON_BUILD_DIR=<dir> to change it)
# with SwiftPM's build folder beside them. Nothing is built in the repo: iCloud tags files with
# extended attributes that codesign refuses, and makes conflict copies of files it is syncing.
set -euo pipefail

cd "$(dirname "$0")"
BUILD_DIR="${REPTON_BUILD_DIR:-$HOME/Developer/Builds/Repton}"
mkdir -p "$BUILD_DIR"

BUILD_FLAGS=(${=SWIFT_BUILD_FLAGS:-} --scratch-path "$BUILD_DIR/.build")
swift build -c release "${BUILD_FLAGS[@]}" --product ReptonApp
swift build -c release "${BUILD_FLAGS[@]}" --product ReptonTwoApp
BIN_DIR="$(swift build -c release --show-bin-path "${BUILD_FLAGS[@]}")"

VERSION="2.5.0"
BUILD_NUM="6"

# Automatically reframe bespoke Pixar Nano Banana artwork when dropped in later
rebuild_icon_from_art() {
    local ART="$1" PNG="$2" ICNS="$3"
    if [[ -f "$ART" && ( ! -f "$PNG" || "$ART" -nt "$PNG" ) ]]; then
        swift "$HOME/Developer/BBCGameKit/Tools/reframe_icon.swift" "$ART" "$PNG" 0
        local WORK_ICON="$(mktemp -d)"
        local ICONSET="$WORK_ICON/AppIcon.iconset"
        mkdir -p "$ICONSET"
        for sz in 16 32 128 256 512; do
            sips -s format png -z "$sz" "$sz" "$PNG" --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null
            local sz2=$((sz * 2))
            sips -s format png -z "$sz2" "$sz2" "$PNG" --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null
        done
        iconutil -c icns "$ICONSET" -o "$ICNS"
        rm -rf "$WORK_ICON"
    fi
}
rebuild_icon_from_art "assets/AppIcon_artwork.png" "assets/AppIcon.png" "assets/AppIcon.icns"
rebuild_icon_from_art "assets/AppIcon2_artwork.png" "assets/AppIcon2.png" "assets/AppIcon2.icns"

# bundle <app name> <executable> <icon in assets> <bundle id> <description>
bundle() {
    local APP_NAME="$1" EXE="$2" ICON="$3" BUNDLE_ID="$4" DESC="$5"
    if [[ ! -x "$BIN_DIR/$EXE" ]]; then
        echo "Release binary not found at $BIN_DIR/$EXE" >&2
        exit 1
    fi
    local WORK="$(mktemp -d)"
    local APP="$WORK/$APP_NAME"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/assets"
    cp "$BIN_DIR/$EXE" "$APP/Contents/MacOS/$EXE"
    chmod +x "$APP/Contents/MacOS/$EXE"

    # The icons are v1.0's; both apps carry the same pictures and level files.
    cp "assets/$ICON" "$APP/Contents/Resources/AppIcon.icns"
    for d in repton2 repton3 screens sprites; do
        ditto --norsrc --noextattr "assets/$d" "$APP/Contents/Resources/assets/$d"
    done

    cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>${EXE}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME%.app}</string>
    <key>CFBundleName</key>
    <string>${APP_NAME%.app}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${BUILD_NUM}</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.arcade-games</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>${DESC}</string>
</dict>
</plist>
PLIST

    printf 'APPL????' > "$APP/Contents/PkgInfo"
    xattr -cr "$APP"
    codesign --force --deep -s - "$APP"
    codesign --verify --deep --strict "$APP"

    rm -rf "$BUILD_DIR/$APP_NAME"
    ditto --norsrc --noextattr "$APP" "$BUILD_DIR/$APP_NAME"
    rm -rf "$WORK"
    echo "Built $BUILD_DIR/$APP_NAME"
}

bundle "Repton.app" ReptonApp AppIcon.icns uk.co.redbreva.repton "Collect diamonds, dodge falling rocks and hatch eggs in Superior Software's 1985 BBC Micro puzzle classic."
bundle "Repton Two.app" ReptonTwoApp AppIcon2.icns uk.co.redbreva.reptontwo "Explore the interconnected cavern world and rebuild the transporter in Superior Software's 1985 sequel."
