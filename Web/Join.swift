import AppleShims
import BBCController
import BBCFrame
import ReptonCore

// Joins Repton, or Repton Two, to the page. ../WebTwo uses this file too.

/// What the Mac's AppDelegate keeps between frames. The class AppDelegate, made from this one, has its frame of the game, from Shell.swift.
class Player: DriverHost {
    let make = makeDriver
    var driver: GameDriver!
    /// The title page, while it is in front of the status page.
    var front: FrontPage?
    let audio = AppAudio()
    let controllerMonitor = BBCControllerMonitor()
    lazy var controllerSession = BBCControllerSession(monitor: controllerMonitor, allowedModes: [.keys, .joystick],
                                                      defaultsKey: "repton.controlMode", selectsControllerOnConnect: true)
    let stripPicture = StripPicture()
    var toastText: String?
    var toastTimer = 0.0
    var toastAccent = NSColor.systemOrange.cgColor
    var nextTick = 0.0

    var down = Set<Key>()
    var pressed: [Key] = [], pressedRepeat: [Key] = []
    var cmdDown = false, cmdF = false, cmdV = false
    var pasted: String?
    var mouseWasDown = false, mouseIsDown = false, clickLatched = false
    var mousePoint: CGPoint?
    var size = CGSize(width: 1024, height: 832)
    var isFullscreen = false
    /// The game's picture, kept until there is another.
    var shown: CGImage?

    init() {
        AssetStore.root = URL(fileURLWithPath: "assets")
        driver = make(audio, Pad(), self)
        if UserDefaults.standard.bool(forKey: "hiresMode") { driver.setHiRes(true) }
        driver.frame(FrameInput())
    }
    func toggleFullscreen() { js_fullscreen() }
}

func makeGame() -> PaintedGame {
    let game = AppDelegate()
    game.openFrontPage()
    return game
}

extension CGContext {
    /// A picture the right way up, though y runs down here.
    func drawUpright(_ i: CGImage, in r: CGRect, _ quality: CGInterpolationQuality) {
        saveGState()
        interpolationQuality = quality
        translateBy(x: 0, y: r.minY + r.maxY)
        scaleBy(x: 1, y: -1)
        draw(i, in: r)
        restoreGState()
    }
}

/// What the Mac's window, and its tick and present, do.
extension AppDelegate: PaintedGame {
    func drawFrame(_ ctx: CGContext, _ size: CGSize) {
        self.size = size
        // One game frame each 20 ms, catching up at most four behind
        let now = CACurrentMediaTime(), dt = 0.02
        if nextTick == 0 || now - nextTick > dt * 4 { nextTick = now }
        var ran = shown == nil
        while now >= nextTick {
            runFrame()
            nextTick += dt
            ran = true
        }
        if ran {
            // While the demo is between lives its last picture stays up
            let from: GameDriver = front?.demo ?? driver
            shown = (front.map { from.isPlaying ? $0.backdrop : nil } ?? frameImage(from)) ?? shown
        }
        ctx.setFillColor(.black)
        ctx.fill(CGRect(origin: .zero, size: size))
        let frame = frameRect(size)
        if let shown { ctx.drawUpright(shown, in: frame, .low) }
        // The lettering is drawn for the canvas's own pixels, so it goes on whole ones
        let scale = ctx.ctm.a, left = (frame.minX * scale).rounded(), top = ((frame.minY + frame.width * 0.75) * scale).rounded()
        let right = (frame.maxX * scale).rounded(), bottom = (frame.maxY * scale).rounded(), width = Int(right - left)
        func place(_ i: CGImage?, _ y0: CGFloat, _ y1: CGFloat) {
            guard let i else { return }
            ctx.drawUpright(i, in: CGRect(x: left / scale, y: y0 / scale, width: (right - left) / scale, height: (y1 - y0) / scale), .low)
        }
        if let front {
            let y = (frame.minY * scale).rounded()
            place(front.overlay(width: width, hires: driver.showingHiRes), y, y + CGFloat(max(width, 16) * 3 / 4))
        }
        place(stripPicture.image(StripLook(keys: front?.keys(driver.strip) ?? stripKeys(driver.strip), hover: driver.stripHover), width: width), top, bottom)
        if let toastText { drawToast(ctx, toastText) }
    }

    private func drawToast(_ ctx: CGContext, _ text: String) {
        let words = NSAttributedString(string: text, attributes: [.font: NSFont.monospacedSystemFont(ofSize: 13, weight: .bold), .foregroundColor: NSColor.white])
        let ts = words.size(), pill = CGRect(x: ((size.width - ts.width) * 0.5 - 16).rounded(), y: 18, width: ts.width.rounded() + 32, height: 32)
        ctx.setFillColor(NSColor(white: 0.06, alpha: 0.88).cgColor)
        ctx.addPath(CGPath(roundedRect: pill, cornerWidth: 16, cornerHeight: 16, transform: nil))
        ctx.fillPath()
        ctx.setStrokeColor(toastAccent)
        ctx.setLineWidth(2)
        ctx.addPath(CGPath(roundedRect: pill.insetBy(dx: 1, dy: 1), cornerWidth: 15, cornerHeight: 15, transform: nil))
        ctx.strokePath()
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
        words.draw(at: CGPoint(x: pill.minX + 16, y: pill.midY - ts.height / 2))
        NSGraphicsContext.restoreGraphicsState()
    }

    func keyDown(_ k: WebKey) { if let key = KEY_CODES[k.keyCode] { keyDown(key, repeat: k.isARepeat) } }
    func keyUp(_ k: WebKey) { if let key = KEY_CODES[k.keyCode] { down.remove(key) } }
    func modifiers(shift: Bool, control: Bool) { setShift(left: shift, right: false) }
    func paste(_ s: String) {
        pasted = s
        cmdV = true
    }
    func mouse(_ kind: Int32, _ button: Int, _ p: CGPoint) {
        mousePoint = kind == 3 ? nil : p
        guard button == 0 else { return }
        if kind == 1 {
            mouseIsDown = true
            clickLatched = true
        }
        if kind == 2 { mouseIsDown = false }
    }

    /// Goes to the status page, which is the game's pause. The Mac game carries on, but a browser stops drawing a page that is out of sight.
    func leave() {
        down.removeAll()
        mouseIsDown = false
        if driver.isPlaying { pressed.append(.f2) }
    }
    func fullscreen(_ on: Bool) { isFullscreen = on }

    /// The digits are only typed, in a password or a name.
    var numberKeysInPlay: Int {
        guard front == nil, let g = (driver as? ReptonDriver)?.game else { return 0 }
        return g.mode == .passwordEntry || g.mode == .highScoreEntry ? 11 : 0
    }

    /// 3 is the diamonds left, 8 how far down the map, 9 whether the map is up, 10 whether the title page is, 11 whether Repton can move.
    func testState(_ which: Int32) -> Double {
        let one = (driver as? ReptonDriver)?.game, two = (driver as? ReptonTwoDriver)?.game
        switch which {
        case 0: return Double(one?.score ?? two!.score)
        case 1: return Double(one?.lives ?? two!.lives)
        case 2: return Double(one?.level ?? two!.currentScreen) + 1
        case 3: return Double(one?.diamondsLeft ?? two!.counters.diamonds)
        case 4: return front != nil ? 0 : one?.mode == .highScoreEntry ? 2 : 1
        case 5: return driver.showingHiRes ? 0 : 2
        case 6:        // on the status page, or on the way there
            if case .dissolve(_, .status)? = one?.mode { return 1 }
            return front == nil && driver.onStatusScreen ? 1 : 0
        case 7: return Double(one?.viewPos.0 ?? two!.viewX)
        case 8: return Double(one?.viewPos.1 ?? two!.viewY)
        case 9:
            if case .miniMap? = two?.mode { return 1 }
            return one?.mode == .miniMap ? 1 : 0
        case 10: return front != nil ? 1 : 0
        default: return driver.isPlaying ? 1 : 0
        }
    }

    /// 0 presses a key, given by its Mac code, for one frame of the game.
    func testSet(_ which: Int32, _ value: Int) { if let key = KEY_CODES[UInt16(value)] { pressed.append(key) } }
}

// MARK: The Mac's proofs, run in the browser

nonisolated(unsafe) var log: [UInt8] = []

/// The picture repton-trace saves with --png.
private func drawProof(_ game: CGImage?, _ hires: Bool, _ overlay: CGImage?, _ strip: StripLook) {
    canvas.begin(scaleX: 1, scaleY: 1)
    if let game { canvas.drawUpright(game, in: CGRect(x: 0, y: 0, width: 2048, height: 1664), hires ? .high : .none) }
    if let overlay { canvas.drawUpright(overlay, in: CGRect(x: 0, y: 0, width: 2048, height: 1536), .low) }
    if let keys = StripPicture().image(strip, width: 2048) { canvas.drawUpright(keys, in: CGRect(x: 0, y: 1536, width: 2048, height: 128), .low) }
    canvas.show()
}

/// Runs a key script from the inbox as repton-trace does, with the newer sprites. Its first line lists the frames to draw. Returns how many
/// bytes its log has.
@_expose(wasm, "test_script") @_cdecl("test_script")
public func testScript(_ bytes: Int32, _ frames: Int32, _ fixes: Int32) -> Int32 {
    let text = inboxText(bytes), wanted = Set(text.prefix { $0 != "\n" }.split(separator: " ").compactMap { Int($0) })
    func shot(_ f: Int, _ px: [UInt32], _ w: Int, _ h: Int, _ strip: StripState, _ hover: Int?) {
        guard wanted.contains(f) else { return }
        let image = CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue),
                            provider: CGDataProvider(data: px.withUnsafeBufferPointer { Bytes(buffer: $0) })!, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
        drawProof(image, w > 1000, nil, StripLook(keys: stripKeys(strip), hover: hover))
    }
    let script = String(text.drop { $0 != "\n" })
    let lines = gameName == "Repton" ? Trace.runRepton(script: script, frames: Int(frames), pixarDiorama: true, onFrame: shot)
        : Trace.runReptonTwo(script: script, frames: Int(frames), fixes: fixes != 0, pixarDiorama: true, onFrame: shot)
    log = Array(lines.joined(separator: "\n").utf8)
    return Int32(log.count)
}

/// Puts the next part of the log in the inbox.
@_expose(wasm, "test_log") @_cdecl("test_log")
public func testLog(_ from: Int32) -> Int32 {
    let part = log[min(Int(from), log.count)...].prefix(1 << 18)
    part.withUnsafeBytes { inbox.copyMemory(from: $0.baseAddress!, byteCount: $0.count) }
    return Int32(part.count)
}

/// Draws the title page (0) or one of its pages of information, as repton-trace --front saves it.
@_expose(wasm, "test_front") @_cdecl("test_front")
public func testFront(_ page: Int32, _ hires: Int32) {
    func make() -> GameDriver { makeDriver(NoSound(), Pad(reader: { nil }), nil) }
    let driver = make()
    driver.setHiRes(hires != 0)
    driver.frame(FrameInput())
    let front = FrontPage(for: driver, makeDemo: make)
    for _ in 0..<60 { front.demo.frame(FrameInput()) }
    if page > 0 { front.show(page == 1 ? .controls : .briefing) }
    drawProof(front.backdrop, hires != 0, front.overlay(width: 2048, hires: hires != 0), StripLook(keys: front.keys(driver.strip)))
}
