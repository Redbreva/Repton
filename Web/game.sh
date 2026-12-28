# What BBCGameKit/Web/web.sh needs to know about this game. ../WebTwo/game.sh, for Repton Two, uses most of this too.
NAME=Repton
KIND=painted                  # it paints its picture itself, and its title page with Core Graphics
MODULE=Repton                 # both games' core is ReptonCore, and
APP=ReptonShell               # both apps are ReptonShell
APP_FILES=()
FILES=(assets/repton3 assets/screens/repton_title.png assets/screens/repton_finished.png)
FONTS=(Menlo-Bold:·✕○△□ Menlo-Regular:· MonospacedSystem-Bold)
# At twice the sizes in HiRes.swift and R2HiRes.swift, as the Hi-Res picture is
GLYPHS=(AvenirNext-Bold:31,32,36,40,42,44,46,48,50,52,56,68,84:•— AvenirNext-DemiBold:26,31,32,36,40,42,44:•—)
SIMD=yes                      # its Hi-Res picture is two million dots, so it is drawn several at a time
PORT=8141                     # where ./web.sh serve puts it on this Mac
DRIVER='ReptonDriver(audio: audio, pad: pad, host: host, pixarDiorama: true)'
# The parts of the shell that are not tied to a Mac window: the strip, the keys, the title page, a frame of the game and the sound.
take() {
  { echo 'import AppleShims'; echo 'import BBCFrame'; echo 'import ReptonCore'
    web "$FROM/FrontPage.swift" | sed -e '/^import /d' -e '/^extension FrontPage {/,/^}/d' -e '/^\/\/\/ For the trace tool/d' -e '/^public func saveFrontPages/d'; } > "$APP/FrontPage.swift"
  { echo 'import AppleShims'; echo 'import BBCFrame'; echo 'import ReptonCore'
    web "$FROM/Shell.swift" | sed -n -e '/^\/\/\/ What the shell needs/,/^public struct ShellConfig/{ /^public struct ShellConfig/d; p; }' \
      -e '/^\/\/\/ The strip.s keys/,/^final class GameView/{ /^final class GameView/d; p; }' -e '/^\/\/\/ The sound chip through/,$p'
    echo 'func makeDriver(_ audio: SoundSink, _ pad: Pad, _ host: DriverHost?) -> GameDriver {'; echo "    $DRIVER"; echo '}'; } > "$APP/Shell.swift"
  { echo 'import AppleShims'; echo 'import BBCController'; echo 'import ReptonCore'; echo 'final class AppDelegate: Player {'
    web "$FROM/Shell.swift" | sed -n -e '/^    private func openFrontPage/,/^    private func buildMenu/{ /^    private func buildMenu/d; p; }' \
      -e '/^    private func runFrame/,/^    private func present/{ /^    private func present/d; p; }' \
      | sed -e 's/^    private /    /' -e 's/window.styleMask.contains(.fullScreen)/isFullscreen/' -e 's/NSPasteboard.general.string(forType: .string)/pasted/' -e 's/view.bounds.size/size/'
    echo '}'; } > "$APP/Frame.swift"
}
# The newer drawing of each sprite where there is one, as the apps use.
FILES+=(assets/sprites/pixar)
for f in "$GAME"/assets/sprites/*.png; do [[ -f "${f:h}/pixar/${f:t}" ]] || FILES+=("assets/sprites/${f:t}"); done
PICTURES=(assets/screens/repton_title.png)
