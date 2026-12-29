// The Mac app around either game: the window (aspect locked, full screen), a 50 Hz frame loop,
// the keys, mouse, clipboard and controllers turned into FrameInput, the picture shown with Core
// Animation, and the sound chip played through AVAudioEngine. v1.0 did this with minifb and cpal.

import AppKit
import AVFoundation
import BBCAppShell
import BBCController
import BBCFrame
import os
import QuartzCore
import ReptonCore

/// What the shell needs from a game's driver.
public protocol GameDriver: AnyObject {
    func frame(_ inp: FrameInput)
    var showingHiRes: Bool { get }
    func setHiRes(_ on: Bool)
    /// In play, where F2 pauses by opening the status screen; and on that screen, where F1 carries on.
    var isPlaying: Bool { get }
    var onStatusScreen: Bool { get }
    var pad: Pad { get }
    /// What has just happened that is to be felt through the controller.
    func takeJolt() -> Jolt?
    var fbLo: [UInt32] { get }
    var fbHi: [UInt32] { get }
    var strip: StripState { get }
    var stripHover: Int? { get }
    /// The best three scores, for a game that keeps them; otherwise how the saved world stands.
    var bestScores: [(name: String, score: UInt32)] { get }
    var worldSoFar: [(String, String)] { get }
}

extension ReptonDriver: GameDriver {
    public var isPlaying: Bool { game.mode == .playing }
    public var onStatusScreen: Bool { game.mode == .status }
    public func takeJolt() -> Jolt? { game.takeJolt() }
    public var bestScores: [(name: String, score: UInt32)] { game.highScoresList().prefix(3).map { ($0.1, $0.0) } }
    public var worldSoFar: [(String, String)] { [] }
}

extension ReptonTwoDriver: GameDriver {
    public var isPlaying: Bool { game.mode == .playing }
    public var onStatusScreen: Bool { game.mode == .status }
    public func takeJolt() -> Jolt? { game.takeJolt() }
    public var bestScores: [(name: String, score: UInt32)] { [] }
    public var worldSoFar: [(String, String)] {
        [("SCORE SO FAR", String(game.score)),
         ("SCREENS VISITED", "\(game.screens.filter { $0.visited }.count) OF 16"),
         ("DIAMONDS LEFT", String(game.counters.diamonds))]
    }
}

public struct ShellConfig {
    public var title: String
    /// The v1.0 save folder copied once into the new one ("BBC Repton" into "Repton").
    public var oldSaveFolder: String
    public var newSaveFolder: String
    public init(title: String, oldSaveFolder: String, newSaveFolder: String) {
        self.title = title
        self.oldSaveFolder = oldSaveFolder
        self.newSaveFolder = newSaveFolder
    }
}

public enum Shell {
    /// Run the app. `make` builds the driver once the sound output and window exist.
    public static func run(_ config: ShellConfig, make: @escaping (SoundSink, Pad, DriverHost?) -> GameDriver) -> Never {
        if let res = Bundle.main.resourceURL?.appendingPathComponent("assets"),
           FileManager.default.fileExists(atPath: res.path) {
            AssetStore.root = res
        } else {
            AssetStore.root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath).appendingPathComponent("assets")
        }
        SaveLocation.migrate(from: config.oldSaveFolder, to: config.newSaveFolder)
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        let delegate = AppDelegate(config: config, make: make)
        app.delegate = delegate
        app.run()
        exit(0)
    }
}

/// The strip's keys, worded as in the other games of the series.
public func stripKeys(_ st: StripState) -> [StripKey] {
    buildButtons(st).map { b in
        var key = StripKey(label: b.keyCap, title: b.label1.uppercased(), status: b.label2.uppercased(),
                           state: !b.enabled ? .dim : b.activeOn ? .on : .normal)
        // The PlayStation button shapes of the frame buffer's font
        for (code, shape) in [("\u{01}", "✕"), ("\u{02}", "○"), ("\u{03}", "△"), ("\u{04}", "□")] {
            key.status = key.status.replacingOccurrences(of: code, with: shape)
        }
        switch b.action {
        case .playSpace where st.inGame:
            key.status = ""
            key.state = .on
        case .toggleController:
            key.title = "CONTROL"
            key.status = st.controllerConnected && st.useController ? "JOYSTICK" : "KEYS"
        case .toggleFullscreen:
            key.title = "FULLSCRN"
            key.status = ""
        case .toggleHiRes:
            key.title = "HI-RES"
            key.status = st.hires ? "ON" : "OFF"
        case .unused:
            key.title = "TITLE"
            key.state = st.onStatus ? .normal : .dim
        default: break
        }
        return key
    }
}

/// Mac key codes (by place on the keyboard) to v1.0's minifb keys.
let KEY_CODES: [UInt16: Key] = [
    0: .a, 11: .b, 8: .c, 2: .d, 14: .e, 3: .f, 5: .g, 4: .h, 34: .i, 38: .j, 40: .k, 37: .l, 46: .m,
    45: .n, 31: .o, 35: .p, 12: .q, 15: .r, 1: .s, 17: .t, 32: .u, 9: .v, 13: .w, 7: .x, 16: .y, 6: .z,
    29: .n0, 18: .n1, 19: .n2, 20: .n3, 21: .n4, 23: .n5, 22: .n6, 26: .n7, 28: .n8, 25: .n9,
    82: .n0, 83: .n1, 84: .n2, 85: .n3, 86: .n4, 87: .n5, 88: .n6, 89: .n7, 91: .n8, 92: .n9,
    49: .space, 27: .minus, 47: .period, 43: .comma, 44: .slash, 41: .semicolon,
    126: .up, 125: .down, 123: .left, 124: .right, 36: .enter, 76: .enter, 53: .escape, 51: .backspace, 117: .delete,
    122: .f1, 120: .f2, 99: .f3, 118: .f4, 96: .f5, 97: .f6, 98: .f7, 100: .f8, 101: .f9, 109: .f10, 103: .f11, 111: .f12,
]

final class GameView: NSView {
    weak var owner: AppDelegate?
    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override var wantsUpdateLayer: Bool { true }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        for t in trackingAreas { removeTrackingArea(t) }
        addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseMoved, .activeInKeyWindow, .inVisibleRect, .mouseEnteredAndExited],
                                       owner: self, userInfo: nil))
    }

    override func keyDown(with event: NSEvent) {
        if event.modifierFlags.contains(.command) { return }
        guard let k = KEY_CODES[event.keyCode] else { return }
        owner?.keyDown(k, repeat: event.isARepeat)
    }

    override func keyUp(with event: NSEvent) {
        if let k = KEY_CODES[event.keyCode] { owner?.down.remove(k) }
    }

    override func flagsChanged(with event: NSEvent) {
        let raw = event.modifierFlags.rawValue
        owner?.setShift(left: raw & 0x2 != 0, right: raw & 0x4 != 0)
        owner?.cmdDown = event.modifierFlags.contains(.command)
    }

    private func local(_ e: NSEvent) -> CGPoint { convert(e.locationInWindow, from: nil) }
    override func mouseMoved(with event: NSEvent) { owner?.mousePoint = local(event) }
    override func mouseDragged(with event: NSEvent) { owner?.mousePoint = local(event) }
    override func mouseEntered(with event: NSEvent) { owner?.mousePoint = local(event) }
    override func mouseExited(with event: NSEvent) { owner?.mousePoint = nil }
    override func mouseDown(with event: NSEvent) {
        owner?.mousePoint = local(event)
        owner?.mouseIsDown = true
        owner?.clickLatched = true
    }
    override func mouseUp(with event: NSEvent) {
        owner?.mousePoint = local(event)
        owner?.mouseIsDown = false
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate, DriverHost {
    private let config: ShellConfig
    private let make: (SoundSink, Pad, DriverHost?) -> GameDriver
    private var window: NSWindow!
    private var view: GameView!
    private var driver: GameDriver!
    /// The title page, while it is in front of the status page.
    private var front: FrontPage?
    private var mouseWasDown = false
    private let audio = AppAudio()
    private let controllerMonitor = BBCControllerMonitor()
    private lazy var controllerSession = BBCControllerSession(
        monitor: controllerMonitor,
        allowedModes: [.keys, .joystick],
        defaultsKey: "repton.controlMode",
        selectsControllerOnConnect: true
    )
    private let picture = CALayer()
    private let overlayLayer = CALayer()
    private let stripLayer = CALayer()
    private let stripPicture = StripPicture()
    private var toastLayer: CATextLayer?
    private var toastText: String?
    private var toastTimer: Double = 0
    private var toastAccent: CGColor = NSColor.systemOrange.cgColor
    private var link: CADisplayLink?
    private var nextTick: CFTimeInterval = 0
    private var keyMonitor: Any?

    var down = Set<Key>()
    private var pressed: [Key] = []
    private var pressedRepeat: [Key] = []
    var cmdDown = false
    private var cmdF = false
    private var cmdV = false
    var mousePoint: CGPoint?
    var mouseIsDown = false
    var clickLatched = false

    init(config: ShellConfig, make: @escaping (SoundSink, Pad, DriverHost?) -> GameDriver) {
        self.config = config
        self.make = make
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        buildMenu()
        // The collection's standard frame: a 1024 x 768 picture over the 64-high key strip
        window = BBCAppShell.makeWindow(BBCWindowConfig(title: config.title), delegate: self)

        view = GameView(frame: NSRect(origin: .zero, size: window.contentLayoutRect.size))
        view.owner = self
        view.wantsLayer = true
        view.layer?.backgroundColor = NSColor.black.cgColor
        picture.contentsGravity = .resize
        view.layer?.addSublayer(picture)
        overlayLayer.contentsGravity = .resize
        view.layer?.addSublayer(overlayLayer)
        stripLayer.contentsGravity = .resize
        view.layer?.addSublayer(stripLayer)
        view.autoresizingMask = [.width, .height]
        window.contentView = view
        let toast = CATextLayer()
        toast.contentsScale = window.backingScaleFactor
        toast.alignmentMode = .center
        toast.font = NSFont.monospacedSystemFont(ofSize: 13, weight: .bold)
        toast.fontSize = 13
        toast.foregroundColor = NSColor.white.cgColor
        toast.backgroundColor = NSColor(white: 0.06, alpha: 0.88).cgColor
        toast.borderWidth = 2
        toast.cornerRadius = 15
        toast.zPosition = 100
        toast.isHidden = true
        view.layer?.addSublayer(toast)
        toastLayer = toast
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(view)

        // Cmd+F and Cmd+V are game keys (full screen, paste) as in v1.0; other Cmd keys go to
        // the menu.
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] e in
            guard let self, e.modifierFlags.contains(.command), !e.modifierFlags.contains(.control) else { return e }
            if e.keyCode == 3 { if !e.isARepeat { self.cmdF = true }; return nil }
            if e.keyCode == 9 { if !e.isARepeat { self.cmdV = true }; return nil }
            return e
        }

        driver = make(audio, Pad(), self)
        // Classic the first time the game is run, then the display last chosen
        if UserDefaults.standard.bool(forKey: "hiresMode") { driver.setHiRes(true) }
        driver.frame(FrameInput())
        openFrontPage()
        let l = view.displayLink(target: self, selector: #selector(tick(_:)))
        l.add(to: .main, forMode: .common)
        link = l
        NSApp.activate(ignoringOtherApps: true)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    /// Keys held when the app loses focus would otherwise stay down.
    func applicationDidResignActive(_ notification: Notification) {
        down.removeAll()
        cmdDown = false
        mouseIsDown = false
    }

    func toggleFullscreen() { window.toggleFullScreen(nil) }

    private func openFrontPage() {
        front = FrontPage(for: driver) { [make] in make(NoSound(), Pad(reader: { nil }), nil) }
    }

    /// While the title page is up it takes its own keys first; F11 on the status page brings it back.
    private func frontPageKeys(_ inp: inout FrameInput) {
        let clicked = inp.mouseDown && !mouseWasDown ? inp.mouse.flatMap { buttonAt($0.0, $0.1) } : nil
        mouseWasDown = inp.mouseDown
        if let front {
            if !front.take(&inp, clicked: clicked) { self.front = nil }
        } else if driver.onStatusScreen, inp.pressed.contains(.f11) || clicked == 10 {
            openFrontPage()
        }
    }

    func keyDown(_ k: Key, repeat isRepeat: Bool) {
        if !isRepeat {
            pressed.append(k)
            down.insert(k)
        }
        pressedRepeat.append(k)
    }

    func setShift(left: Bool, right: Bool) {
        if left { down.insert(.leftShift) } else { down.remove(.leftShift) }
        if right { down.insert(.rightShift) } else { down.remove(.rightShift) }
    }

    private func buildMenu() {
        let name = config.title
        let main = NSMenu()
        let appItem = NSMenuItem()
        main.addItem(appItem)
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: "About \(name)", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Hide \(name)", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Quit \(name)", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appItem.submenu = appMenu
        let gameItem = NSMenuItem()
        main.addItem(gameItem)
        let gameMenu = NSMenu(title: "Game")
        gameMenu.addItem(withTitle: "Pause / Resume (F2 / F1)", action: #selector(menuPause), keyEquivalent: "p")
        gameMenu.addItem(withTitle: "Return to Title (Esc)", action: #selector(menuTitle), keyEquivalent: "")
        gameItem.submenu = gameMenu
        let viewItem = NSMenuItem()
        main.addItem(viewItem)
        let viewMenu = NSMenu(title: "View")
        let fs = viewMenu.addItem(withTitle: "Toggle Full Screen", action: #selector(menuFullScreen), keyEquivalent: "f")
        fs.keyEquivalentModifierMask = [.command, .control]
        viewItem.submenu = viewMenu
        NSApp.mainMenu = main
    }

    @objc func menuPause() {
        if driver.isPlaying { pressed.append(.f2) } else if driver.onStatusScreen { pressed.append(.f1) }
    }
    @objc func menuTitle() { pressed.append(.escape) }
    @objc func menuFullScreen() { window.toggleFullScreen(nil) }

    /// v1.0's drift-free 50 Hz pacing: one game frame each 20 ms, catching up at most four
    /// frames behind and starting again from now after a longer stall.
    @objc func tick(_ l: CADisplayLink) {
        let now = CACurrentMediaTime()
        let dt = 0.02
        if nextTick == 0 { nextTick = now }
        if now - nextTick > dt * 4 { nextTick = now }
        var ran = false
        while now >= nextTick {
            runFrame()
            nextTick += dt
            ran = true
        }
        if ran { present() }
    }

    private func runFrame() {
        controllerMonitor.refreshController()
        let prevLow = controllerSession.showLowBatteryBanner
        let tick = controllerSession.tick(dt: 0.02, isPlaying: driver.isPlaying && driver.pad.useController,
                                          isPaused: driver.onStatusScreen, allowBatteryPopup: true)
        if tick.shouldAutoPause {
            pressed.append(.f2)   // the status screen is Repton's pause
            toastText = "CONTROLLER DISCONNECTED - PRESS SPACE TO CARRY ON"
            toastTimer = 8
            toastAccent = NSColor.systemOrange.cgColor
        } else if tick.modeChanged && !tick.didReconnect {
            toastText = "CONTROLLER DISCONNECTED"
            toastTimer = 4.5
            toastAccent = NSColor.systemOrange.cgColor
        } else if tick.didReconnect && tick.afterDropOut {
            toastText = "CONTROLLER RECONNECTED"
            toastTimer = 3.0
            toastAccent = NSColor.systemGreen.cgColor
        } else if !prevLow && controllerSession.showLowBatteryBanner {
            toastText = "CONTROLLER BATTERY LOW (\(controllerSession.lowBatteryToastPercent)%)"
            toastTimer = 4.5
            toastAccent = NSColor.systemOrange.cgColor
        }
        if toastTimer > 0 {
            toastTimer = max(0, toastTimer - 0.02)
            if toastTimer == 0 { toastText = nil }
        }

        var inp = FrameInput()
        inp.down = down
        inp.pressed = pressed
        inp.pressedRepeat = pressedRepeat
        inp.cmdDown = cmdDown
        inp.cmdFPressed = cmdF
        inp.cmdVPressed = cmdV
        if cmdV { inp.clipboard = NSPasteboard.general.string(forType: .string) }
        inp.fullscreen = window.styleMask.contains(.fullScreen)
        inp.mouse = mousePoint.flatMap { mapMouse($0, view.bounds.size) }
        inp.mouseDown = mouseIsDown || clickLatched
        pressed = []
        pressedRepeat = []
        cmdF = false
        cmdV = false
        clickLatched = false
        let wasHiRes = driver.showingHiRes
        frontPageKeys(&inp)
        driver.frame(inp)
        if let jolt = driver.takeJolt(), driver.pad.useController { rumble(jolt) }
        if let front {
            if driver.onStatusScreen { front.step(hires: driver.showingHiRes) } else { self.front = nil }
        }
        if driver.showingHiRes != wasHiRes { UserDefaults.standard.set(!wasHiRes, forKey: "hiresMode") }
    }

    private func rumble(_ jolt: Jolt) {
        func play(_ strength: Float, _ sharpness: Float, _ seconds: Double) {
            controllerMonitor.playRumble(impactIntensity: strength, impactSharpness: 0.8, continuousIntensity: strength * 0.8,
                                         continuousSharpness: sharpness, duration: seconds, decayTail: true)
        }
        switch jolt {
        case .thud(let near): play(0.75 * near, 0.25, 0.1)
        case .hatch(let near): play(0.65 * near, 0.7, 0.22)
        case .transporter: play(0.6, 0.6, 0.45)
        case .death: play(1, 0.3, 0.6)
        }
    }

    /// The standard 1024 x 832 frame fitted to the view with black bars. The 960 x 832 frame buffer
    /// fills it: a full BBC screen shown at 4:3, a fifteenth wider than square pixels.
    private func frameRect(_ size: CGSize) -> CGRect {
        let k = min(size.width / 1024, size.height / 832)
        return CGRect(x: (size.width - 1024 * k) / 2, y: (size.height - 832 * k) / 2, width: 1024 * k, height: 832 * k)
    }

    /// A point in the view, in frame-buffer pixels.
    private func mapMouse(_ p: CGPoint, _ size: CGSize) -> (Float, Float)? {
        let r = frameRect(size)
        if r.width <= 0 || r.height <= 0 { return nil }
        let fx = Float((p.x - r.minX) / r.width) * Float(WIN_W)
        let fy = Float((p.y - r.minY) / r.height) * Float(WIN_H)
        return fx >= 0 && fx < Float(WIN_W) && fy >= 0 && fy < Float(WIN_H) ? (fx, fy) : nil
    }

    private func present() {
        // While the demo is between lives its last picture stays up
        let shown: GameDriver = front?.demo ?? driver
        let img = front.map { shown.isPlaying ? $0.backdrop : nil } ?? frameImage(shown)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        picture.frame = frameRect(view.bounds.size)
        if let img { picture.contents = img }
        // The strip over the bottom of the picture, on whole pixels so its lettering stays sharp
        let scale = window.backingScaleFactor, frame = picture.frame
        let left = (frame.minX * scale).rounded(), top = ((frame.minY + frame.width * 0.75) * scale).rounded()
        let right = (frame.maxX * scale).rounded(), bottom = (frame.maxY * scale).rounded()
        stripLayer.frame = CGRect(x: left / scale, y: top / scale, width: (right - left) / scale, height: (bottom - top) / scale)
        stripLayer.contents = stripPicture.image(StripLook(keys: front?.keys(driver.strip) ?? stripKeys(driver.strip), hover: driver.stripHover),
                                                 width: Int(right - left))
        overlayLayer.isHidden = front == nil
        if let front {
            overlayLayer.frame = CGRect(x: frame.minX, y: frame.minY, width: frame.width, height: frame.width * 0.75)
            overlayLayer.contents = front.overlay(width: Int(right - left), hires: driver.showingHiRes)
        }
        if let toast = toastLayer {
            if let text = toastText {
                let attrs: [NSAttributedString.Key: Any] = [
                    .font: NSFont.monospacedSystemFont(ofSize: 13, weight: .bold),
                ]
                let ts = (text as NSString).size(withAttributes: attrs)
                let pillW = ts.width + 32
                let pillH: CGFloat = 32
                toast.contentsScale = window.backingScaleFactor
                toast.string = "  \(text)  "
                toast.borderColor = toastAccent
                toast.cornerRadius = pillH * 0.5
                toast.frame = CGRect(x: (view.bounds.width - pillW) * 0.5, y: 18, width: pillW, height: pillH)
                toast.isHidden = false
            } else {
                toast.isHidden = true
            }
        }
        CATransaction.commit()
    }
}

/// The sound chip through AVAudioEngine at the output's own rate, as v1.0's cpal stream: game
/// events are queued (at most 256) and taken by the audio thread without waiting.
final class AppAudio: SoundSink {
    private let engine = AVAudioEngine()
    private let queue = OSAllocatedUnfairLock(initialState: [SoundEvent]())
    private let hires = OSAllocatedUnfairLock(initialState: false)

    init() {
        let rate = engine.outputNode.outputFormat(forBus: 0).sampleRate
        let sr = rate > 0 ? rate : 48_000
        guard let format = AVAudioFormat(standardFormatWithSampleRate: sr, channels: 2) else { return }
        let state = BbcSoundState(sampleRate: Int(sr))
        let queue = self.queue, hires = self.hires
        let node = AVAudioSourceNode(format: format) { _, _, frameCount, ablPointer in
            let abl = UnsafeMutableAudioBufferListPointer(ablPointer)
            guard abl.count >= 2,
                  let l = abl[0].mData?.assumingMemoryBound(to: Float.self),
                  let r = abl[1].mData?.assumingMemoryBound(to: Float.self) else { return noErr }
            state.setHires(hires.withLock { $0 })
            if let evs = queue.withLockIfAvailable({ q -> [SoundEvent] in
                let taken = q
                q.removeAll(keepingCapacity: true)
                return taken
            }) {
                for ev in evs { state.handleEvent(ev) }
            }
            for i in 0 ..< Int(frameCount) {
                let (a, b) = state.nextStereoSample(sr)
                l[i] = a
                r[i] = b
            }
            return noErr
        }
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: format)
        try? engine.start()
    }

    func push(_ ev: SoundEvent) {
        queue.withLock { q in
            if q.count >= 256 { q.removeFirst() }
            q.append(ev)
        }
    }

    func setHires(_ enabled: Bool) { hires.withLock { $0 = enabled } }
}
