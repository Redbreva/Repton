#!/bin/zsh
# Builds the v1 download (the Rust apps) from a git tag, outside iCloud Drive:
#   ~/Developer/Builds/Repton/dist/Repton-v<version>-Rust-macOS-arm64.zip  (Repton.app and Repton Two.app)
#   ~/Developer/Builds/Repton/dist/SHA256SUMS-v<version>.txt
# Usage: packaging/package_v1.sh 1.0 [tag]   (tag defaults to v<version>; HEAD for a trial)
# Needs Rust with the crates already fetched. REPTON_BUILD_DIR=<dir> to build somewhere else.
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION="${1:?usage: package_v1.sh VERSION [TAG]}"
TAG="${2:-v$VERSION}"
NAME="Repton-v${VERSION}-Rust-macOS-arm64"
BUILD_DIR="${REPTON_BUILD_DIR:-$HOME/Developer/Builds/Repton}"
DIST="$BUILD_DIR/dist"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
SRC="$WORK/src"
mkdir -p "$SRC"
git archive --format=tar "$TAG" | tar -x -C "$SRC"

(cd "$SRC" && CARGO_TARGET_DIR="$BUILD_DIR/rust-target" cargo build --release --offline --quiet --bins)

# app NAME BINARY ICON SCRIPT: the bundle bundle_app.sh / bundle_repton2.sh make, with this version
app() {
    local A="$WORK/$NAME/$1"
    mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources"
    cp "$BUILD_DIR/rust-target/release/$2" "$A/Contents/MacOS/$2"
    cp "$SRC/assets/$3" "$A/Contents/Resources/AppIcon.icns"
    sed -n '/<?xml/,/<\/plist>/p' "$SRC/$4" | sed "s#\${VERSION}#${VERSION}#g" > "$A/Contents/Info.plist"
    printf 'APPL????' > "$A/Contents/PkgInfo"
    xattr -cr "$A"
    codesign --force --deep -s - "$A"
    codesign --verify --deep --strict "$A"
}
app "Repton.app" bbc_repton AppIcon.icns bundle_app.sh
app "Repton Two.app" bbc_repton2 AppIcon2.icns bundle_repton2.sh

mkdir -p "$DIST"
rm -f "$DIST/$NAME.zip" "$DIST/SHA256SUMS-v${VERSION}.txt"
(cd "$WORK" && ditto -c -k --norsrc --noextattr --keepParent "$NAME" "$DIST/$NAME.zip")
(cd "$DIST" && shasum -a 256 "$NAME.zip" > "SHA256SUMS-v${VERSION}.txt")
ls -l "$DIST"
cat "$DIST/SHA256SUMS-v${VERSION}.txt"
