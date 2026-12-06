#!/bin/zsh
# Builds Repton.app and Repton Two.app (Swift) and packages them together for a GitHub release:
#   ~/Developer/Builds/Repton/dist/Repton-v<version>-macOS-arm64.dmg, .zip and SHA256SUMS-v<version>.txt
# The .dmg holds both apps, the PDF user guide (built here from docs/guide/) and an Applications
# link; the .zip holds a folder with both apps and the guide.
# Usage: ./package_release.sh 2.0
# Outside iCloud Drive (REPTON_BUILD_DIR to change it), as bundle_apps.sh builds.
set -euo pipefail

cd "$(dirname "$0")"
VERSION="${1:-2.0}"
NAME="Repton-v${VERSION}-macOS-arm64"
BUILD_DIR="${REPTON_BUILD_DIR:-$HOME/Developer/Builds/Repton}"
DIST="$BUILD_DIR/dist"

./bundle_apps.sh

# The user guide is built, not kept in git: it goes beside the app in both downloads.
python3 docs/guide/build_guide.py
GUIDE="Repton_UserGuide.pdf"

mkdir -p "$DIST"
rm -f "$DIST/${NAME}.zip" "$DIST/${NAME}.dmg" "$DIST/SHA256SUMS-v${VERSION}.txt"

STAGE="$(mktemp -d)"
mkdir "$STAGE/$NAME"
for app in "Repton.app" "Repton Two.app"; do
    ditto --norsrc --noextattr "$BUILD_DIR/$app" "$STAGE/$NAME/$app"
done
cp "$GUIDE" "$STAGE/$NAME/"
(cd "$STAGE" && ditto -c -k --norsrc --noextattr --keepParent "$NAME" "$DIST/${NAME}.zip")
ln -s /Applications "$STAGE/$NAME/Applications"
hdiutil create -volname "Repton ${VERSION}" -srcfolder "$STAGE/$NAME" -ov -format UDZO -fs HFS+ "$DIST/${NAME}.dmg" >/dev/null
rm -rf "$STAGE"

(cd "$DIST" && shasum -a 256 "${NAME}.dmg" "${NAME}.zip" > "SHA256SUMS-v${VERSION}.txt")
ls -l "$DIST"
cat "$DIST/SHA256SUMS-v${VERSION}.txt"
