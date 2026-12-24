// The title page both apps open on, and its two pages of information: a game that plays itself, with the title, how
// to start and the best scores over it, as in the other games of the series. It sits in front of the original status
// page and knows nothing of the game being played, so the games and their proof scripts are as they were.

import AppKit
import BBCFrame
import ReptonCore

final class FrontPage {
    enum Page: Equatable { case title, controls, briefing }

    private(set) var page = Page.title
    let isTwo: Bool
    /// The three lines under the prompt.
    private let rows: [(String, String)]
    private let numbered: Bool
    private let makeDemo: () -> GameDriver
    private(set) var demo: GameDriver
    private var ticks = 0
    private var stalled = 0
    private var way: Key?

    private struct Look: Equatable { var page: Page, hires: Bool, bright: Bool, width: Int }
    private var shown: Look?
    private var picture: CGImage?

    /// `makeDemo` builds a silent game with no controller for the page to play.
    init(for driver: GameDriver, makeDemo: @escaping () -> GameDriver) {
        isTwo = driver is ReptonTwoDriver
        let best = driver.bestScores
        numbered = !best.isEmpty
        rows = numbered ? best.map { ($0.name.trimmingCharacters(in: CharacterSet(charactersIn: "* ")), String($0.score)) } : driver.worldSoFar
        self.makeDemo = makeDemo
        demo = makeDemo()
        demo.setHiRes(driver.showingHiRes)
        start()
    }

    /// Takes the demo past the status page before it is first seen.
    private func start() {
        var first = FrameInput()
        first.pressed = [.q]   // with the sound off there is no opening tune to wait for
        let hires = demo.showingHiRes
        demo.setHiRes(false)
        demo.frame(first)
        for _ in 0 ..< 400 where !demo.isPlaying {
            var inp = FrameInput()
            if demo.onStatusScreen { inp.pressed = [.space] }
            demo.frame(inp)
        }
        demo.setHiRes(hires)
        demo.frame(FrameInput())
        ticks = 0
        stalled = 0
    }

    func show(_ p: Page) { page = page == p ? .title : p }

    /// Takes the keys that mean something else here and leaves the rest for the game waiting behind on its status page.
    /// `clicked` is the strip button the mouse has just pressed. False when the player asks for the status page.
    func take(_ inp: inout FrameInput, clicked: Int?) -> Bool {
        func used(_ key: Key, _ button: Int) -> Bool { inp.pressed.contains(key) || clicked == button }
        if used(.f2, 1) || inp.pressed.contains(.enter) {
            inp.pressed.removeAll { $0 == .f2 || $0 == .enter }
            return false
        }
        if used(.f7, 6) { show(.controls) }
        if used(.f8, 7) { show(.briefing) }
        if used(.f11, 10) || inp.pressed.contains(.escape) { page = .title }
        // Repton Two's F4 and P save the world, and there is nothing new to save yet
        let taken: Set<Key> = isTwo ? [.f4, .p, .f7, .f8, .f11, .escape, .r] : [.f7, .f8, .f11, .escape, .r]
        inp.pressed.removeAll { taken.contains($0) }
        if let clicked, [6, 7, 10].contains(clicked) || (isTwo && clicked == 3) { inp.mouse = nil }
        return true
    }

    /// One 50 Hz frame of the demo: Repton wanders for a minute, then starts again.
    func step(hires: Bool) {
        if demo.showingHiRes != hires { demo.setHiRes(hires) }
        ticks += 1
        var inp = FrameInput()
        if demo.isPlaying {
            stalled = 0
            if ticks % 30 == 0 { way = [.up, .down, .left, .right, .left, .right].randomElement() }
            if let way { inp.down = [way] }
            if ticks > 3000 {
                inp.pressed = [.r]
                ticks = 0
            }
        } else {
            stalled += 1
            if demo.onStatusScreen { inp.pressed = [.space] }
            if stalled > 500 {
                demo = makeDemo()
                demo.setHiRes(hires)
                start()
                return
            }
        }
        demo.frame(inp)
    }

    /// The strip as it reads in front of the status page.
    func keys(_ st: StripState) -> [StripKey] {
        var k = stripKeys(st)
        k[1] = StripKey(label: "F2", title: "STATUS")
        if isTwo { k[3].state = .dim }
        k[6] = StripKey(label: "F7", title: "CONTROLS", state: page == .controls ? .on : .normal)
        k[7] = StripKey(label: "F8", title: "BRIEFING", state: page == .briefing ? .on : .normal)
        k[10] = StripKey(label: "F11", title: "TITLE", state: page == .title ? .dim : .normal)
        return k
    }

    // MARK: - Drawing

    /// The demo's picture, softened in Hi-Res so that the lettering stands out.
    var backdrop: CGImage? {
        frameImage(demo).flatMap { demo.showingHiRes ? TitleBackdrop.soften($0) : $0 }
    }

    /// The lettering over the demo, `width` pixels wide and three quarters of that high, drawn again only when it changes.
    func overlay(width: Int, hires: Bool) -> CGImage? {
        let look = Look(page: page, hires: hires, bright: page != .title || ticks % 50 < 25, width: max(width, 16))
        if look == shown, let picture { return picture }
        let h = look.width * 3 / 4
        guard let ctx = CGContext(data: nil, width: look.width, height: h, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        ctx.setAllowsFontSmoothing(false)
        ctx.scaleBy(x: CGFloat(look.width) / 1024, y: CGFloat(look.width) / 1024)
        PagePainter.draw(in: ctx, picture: CGRect(x: 0, y: 0, width: 1024, height: 768), flipped: false, hires: hires) { p in
            switch page {
            case .title: p.draw(titlePage, logo: hires ? logo : nil, bright: look.bright)
            case .controls: p.draw(controls)
            case .briefing: p.draw(briefing)
            }
        }
        shown = look
        picture = ctx.makeImage()
        return picture
    }

    private lazy var logo: CGImage? = NSImage(contentsOf: AssetStore.root.appendingPathComponent("screens/\(isTwo ? "repton2" : "repton")_title.png"))?
        .cgImage(forProposedRect: nil, context: nil, hints: nil)

    private var titlePage: TitlePage {
        let (r, y, g) = (BBCTitle.red, BBCTitle.yellow, BBCTitle.green)
        return TitlePage(
            title: isTwo ? "REPTON 2" : "REPTON+", titleRows: isTwo ? [r, r, r, y, y, y, g, g] : [y, y, y, g, g, g, r, r],
            tagline: isTwo ? "ONE WORLD.  SIXTEEN SCREENS." : "TAKE THE DIAMONDS.  MIND THE ROCKS.",
            rows: rows.map { .init(String($0.0.prefix(20)), $0.1) }, numbered: numbered,
            hint: "F2 STATUS PAGE   ·   F7 CONTROLS   ·   F8 BRIEFING")
    }

    private var controls: InfoPage {
        InfoPage("CONTROLS", sections: [
            .init("KEYBOARD", rows: [
                .init("MOVE", "ARROWS,  OR  Z  X  ;  /"),
                .init("PLAY, OR CARRY ON", "SPACE  OR  F1"),
                .init("STATUS PAGE (PAUSE)", "RETURN  OR  F2"),
                .init("MAP", "M  OR  F3"),
                isTwo ? .init("SAVE THE WORLD", "F4") : .init("PASSWORDS AND SCREENS", "P  OR  F4"),
                .init("LOSE A LIFE, IF TRAPPED", "ESC  OR  F7"),
                .init(isTwo ? "NEW WORLD" : "NEW GAME", "R  OR  F8"),
            ]),
            .init("CONTROLLER, CHOSEN WITH F9", rows: [
                .init("MOVE", "D-PAD OR LEFT STICK"),
                .init("PLAY, OR CARRY ON", "A / CROSS"),
                .init("STATUS PAGE (PAUSE)", "B / CIRCLE"),
                .init("MAP", "Y / TRIANGLE"),
                .init("LOSE A LIFE, IF TRAPPED", "BOTH SHOULDER BUTTONS"),
            ]),
        ], foot: "F7 OR ESC TO GO BACK   ·   SPACE TO PLAY")
    }

    private var briefing: InfoPage {
        InfoPage("BRIEFING", sections: [
            .init(text: isTwo ? [
                "Sixteen screens make one world, joined by transporters that",
                "work once each. Clear every diamond, all the earth, every",
                "monster, 42 jigsaw pieces and 64 transporters: each job done",
                "removes a pair of the skulls that guard the end on screen A.",
                "The world is saved whenever you open the status page.",
            ] : [
                "Take every diamond on the screen before the time runs out.",
                "Rocks fall when you dig from under them, and roll off curved",
                "walls. Push them sideways if there is room. A key turns every",
                "safe into a diamond. F4 chooses from the Repton 3 screens, where",
                "a timebomb waits until the last diamond has gone.",
            ]),
            .init("DANGERS", rows: [
                .init("ROCKS AND EGGS", "deadly if they land on you"),
                .init("MONSTERS", "hatch from fallen eggs and hunt you"),
                .init(isTwo ? "SKULLS" : "SKULLS (REPTON 3)", "never touch them"),
                .init(isTwo ? "SPIRITS" : "SPIRITS (REPTON 3)", "follow the walls: lead them to a cage"),
                isTwo ? .init("METEORS", "fall on screen A") : .init("FUNGUS (REPTON 3)", "spreads, and kills"),
            ]),
            .init("SCORING", rows: isTwo
                ? [.init("DIAMOND", "50"), .init("KEY", "30"), .init("JIGSAW PIECE", "250"), .init("CRUSHED MONSTER", "500"), .init("THE END", "5000")]
                : [.init("DIAMOND", "50"), .init("KEY (REPTON 3)", "30"), .init("CRUSHED MONSTER", "500"), .init("CROWN (REPTON 3)", "500")]),
        ], foot: "F8 OR ESC TO GO BACK   ·   SPACE TO PLAY")
    }
}

extension FrontPage {
    /// Saves the three pages in both pictures, for the guide and for checking.
    static func savePictures(two: Bool, to folder: URL) {
        func make() -> GameDriver {
            let silent = NoSound(), pad = Pad(reader: { nil })
            return two ? ReptonTwoDriver(audio: silent, pad: pad, pixarDiorama: true) : ReptonDriver(audio: silent, pad: pad, pixarDiorama: true)
        }
        for hires in [false, true] {
            let driver = make()
            driver.setHiRes(hires)
            driver.frame(FrameInput())
            let front = FrontPage(for: driver, makeDemo: make)
            for _ in 0 ..< 60 { front.demo.frame(FrameInput()) }
            for (page, name) in [(Page.title, "title"), (.controls, "controls"), (.briefing, "briefing")] {
                front.page = page
                guard let ctx = CGContext(data: nil, width: 2048, height: 1664, bitsPerComponent: 8, bytesPerRow: 0,
                                          space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
                else { return }
                let whole = CGRect(x: 0, y: 0, width: 2048, height: 1664)
                ctx.interpolationQuality = hires ? .high : .none
                if let game = front.backdrop { ctx.draw(game, in: whole) }
                if let text = front.overlay(width: 2048, hires: hires) { ctx.draw(text, in: CGRect(x: 0, y: 128, width: 2048, height: 1536)) }
                if let strip = StripPicture().image(StripLook(keys: front.keys(driver.strip)), width: 2048) {
                    ctx.draw(strip, in: CGRect(x: 0, y: 0, width: 2048, height: 128))
                }
                let url = folder.appendingPathComponent("\(two ? "r2_" : "")\(name)_\(hires ? "hires" : "bbc").png")
                guard let image = ctx.makeImage(),
                      let dest = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil) else { return }
                CGImageDestinationAddImage(dest, image, nil)
                CGImageDestinationFinalize(dest)
            }
        }
    }
}

/// For the trace tool, which is outside this module.
public func saveFrontPages(two: Bool, to folder: URL) { FrontPage.savePictures(two: two, to: folder) }

/// The demo makes no sound.
final class NoSound: SoundSink {
    func push(_ ev: SoundEvent) {}
    func setHires(_ enabled: Bool) {}
}

/// The frame a driver last drew.
func frameImage(_ driver: GameDriver) -> CGImage? {
    let hi = driver.showingHiRes
    let w = hi ? HIRES_W : WIN_W, h = hi ? HIRES_H : WIN_H
    let data = (hi ? driver.fbHi : driver.fbLo).withUnsafeBufferPointer { Data(buffer: $0) }
    guard let provider = CGDataProvider(data: data as CFData) else { return nil }
    return CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4,
                   space: CGColorSpace(name: CGColorSpace.sRGB)!,
                   bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue),
                   provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
}
