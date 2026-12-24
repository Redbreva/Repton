// One 50 Hz frame of Repton, as v1.0's main loop ran it (src/main.rs) but without the window: the
// app (or the trace) says which keys are down, which were pressed this frame, where the mouse is,
// and the driver runs the controller, the text entry, the game, the key strip and the mouse, then
// draws the BBC picture or the Hi-Res one.

import Foundation

public enum Key: Hashable, CaseIterable {
    case a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t, u, v, w, x, y, z
    case n0, n1, n2, n3, n4, n5, n6, n7, n8, n9
    case space, minus, period, comma, slash, semicolon
    case up, down, left, right, enter, escape, backspace, delete
    case f1, f2, f3, f4, f5, f6, f7, f8, f9, f10, f11, f12
    case leftShift, rightShift
}

public let F_KEYS: [Key] = [.f1, .f2, .f3, .f4, .f5, .f6, .f7, .f8, .f9, .f10, .f11, .f12]

/// The window's state for one frame.
public struct FrameInput {
    /// Keys held down now.
    public var down: Set<Key> = []
    /// Keys that went down this frame (minifb's is_key_pressed with no repeat), in order.
    public var pressed: [Key] = []
    /// Keys that went down or auto-repeated this frame (KeyRepeat::Yes), in order.
    public var pressedRepeat: [Key] = []
    public var cmdDown = false
    public var cmdFPressed = false
    public var cmdVPressed = false
    /// The clipboard, read when Cmd+V was pressed.
    public var clipboard: String?
    public var fullscreen = false
    /// The mouse in 960 x 832 picture coordinates, or nil when outside the picture.
    public var mouse: (Float, Float)?
    public var mouseDown = false
    public init() {}

    func isDown(_ k: Key) -> Bool { down.contains(k) }
    func isPressed(_ k: Key) -> Bool { pressed.contains(k) }
    func isPressedRepeat(_ k: Key) -> Bool { pressedRepeat.contains(k) }
}

/// Where the driver sends the window actions it cannot do itself.
public protocol DriverHost: AnyObject {
    func toggleFullscreen()
}

/// The driver's sound output: the app's audio engine or the trace log.
public final class ReptonDriver {
    public let game: ReptonGame
    public let pad: Pad
    public let audio: SoundSink
    public weak var host: DriverHost?
    public let pixarDiorama: Bool
    public private(set) var hiresMode = false
    public private(set) var hiresRenderer: HiResRenderer?
    public var fbLo = [UInt32](repeating: 0, count: WIN_W * WIN_H)
    public var fbHi: [UInt32] = []
    private var prevMouseDown = false
    private var flashBtn: (Int, UInt8)?
    /// What the last frame's key strip showed, and the button under the mouse or just pressed. The app draws
    /// its own strip from these over the one in the frame buffer, which stays as the trace knows it.
    public private(set) var strip = StripState()
    public private(set) var stripHover: Int?

    public init(audio: SoundSink, pad: Pad = Pad(), host: DriverHost? = nil, pixarDiorama: Bool = false) {
        self.audio = audio
        self.pad = pad
        self.host = host
        self.pixarDiorama = pixarDiorama
        game = ReptonGame(blockTitle: pixarDiorama)
    }

    /// True when the last frame drew the Hi-Res picture (fbHi, HIRES_W x HIRES_H), else fbLo.
    public var showingHiRes: Bool { hiresMode }

    public func setHiRes(_ on: Bool) {
        hiresMode = on
        audio.setHires(on)
    }

    public func frame(_ inp: FrameInput) {
        let fullscreen = inp.fullscreen
        if inp.cmdFPressed {
            dispatch(.toggleFullscreen)
            flashBtn = (9, 8)
        }

        let padInput = pad.poll(inGame: game.mode == .playing, onPassword: game.mode == .passwordEntry)

        if game.isTextEntry {
            if inp.cmdVPressed {
                if let clip = inp.clipboard {
                    for ch in rustTrim(clip).unicodeScalars where ch != "\n" && ch != "\r" { game.pushTextChar(ch) }
                }
            } else if !inp.cmdDown {
                handleTextEntryKeys(inp)
            }
            if game.mode == .passwordEntry {
                let up = inp.isDown(.up) || (padInput?.up ?? false)
                let down = inp.isDown(.down) || (padInput?.down ?? false)
                let left = inp.isDown(.left) || (padInput?.left ?? false)
                let right = inp.isDown(.right) || (padInput?.right ?? false)
                let launch = padInput?.spacePressed ?? false
                let cancel = inp.isPressed(.escape) || inp.isPressed(.f4) || (padInput?.escapePressed ?? false)
                game.handlePasswordNav(up: up, down: down, left: left, right: right, launch: launch, cancel: cancel, audio)
            }
            if inp.isPressed(.f10) {
                dispatch(.toggleFullscreen)
                flashBtn = (9, 8)
            }
            if inp.isPressed(.f12) {
                dispatch(.toggleHiRes)
                flashBtn = (11, 8)
            }
        } else {
            let kb = readGameInput(inp)
            var input = kb
            if let pi = padInput {
                input.up = pi.up
                input.down = pi.down
                input.left = pi.left
                input.right = pi.right
                input.spacePressed = pi.spacePressed || kb.spacePressed
                input.returnPressed = pi.returnPressed || kb.returnPressed
                input.escapePressed = pi.escapePressed || kb.escapePressed
                input.mapPressed = pi.mapPressed || kb.mapPressed
                input.passwordPressed = pi.passwordPressed || kb.passwordPressed
                input.restartPressed = pi.restartPressed || kb.restartPressed
                input.soundOnPressed = pi.soundOnPressed || kb.soundOnPressed
                input.soundOffPressed = pi.soundOffPressed || kb.soundOffPressed
                input.musicOnPressed = pi.musicOnPressed || kb.musicOnPressed
                input.musicOffPressed = pi.musicOffPressed || kb.musicOffPressed
            }
            game.tickVsync(input, audio)

            let btns = buildButtons(stripState(fullscreen))
            for (idx, k) in F_KEYS.enumerated() where inp.isPressed(k) && btns[idx].enabled {
                dispatch(btns[idx].action)
                flashBtn = (idx, 8)
            }
        }

        let hover = inp.mouse.flatMap { buttonAt($0.0, $0.1) }
        let colTab = inp.mouse.flatMap { game.collectionTabAt($0.0, $0.1, hiresMode) }
        game.hoveredCollectionTab = colTab
        let packTab = inp.mouse.flatMap { game.packTabAt($0.0, $0.1, hiresMode) }
        game.hoveredPackTab = packTab
        let pwRow = inp.mouse.flatMap { game.passwordRowAt($0.0, $0.1, hiresMode) }
        game.setHoveredPasswordRow(pwRow)

        if inp.mouseDown && !prevMouseDown {
            if let col = colTab {
                game.selectBrowsingCollection(col)
            } else if let tab = packTab {
                game.selectBrowsingPack(tab)
            } else if let lvl = pwRow {
                game.launchLevel(game.browsingPackIdx, lvl, audio)
            } else if let idx = hover {
                let btns = buildButtons(stripState(fullscreen))
                if btns[idx].enabled {
                    dispatch(btns[idx].action)
                    flashBtn = (idx, 8)
                }
            }
        }
        prevMouseDown = inp.mouseDown

        var activeFlash: Int?
        if let (idx, rem) = flashBtn {
            flashBtn = rem > 1 ? (idx, rem - 1) : nil
            activeFlash = idx
        }

        let st = stripState(fullscreen)
        strip = st
        stripHover = hover ?? activeFlash
        if hiresMode {
            if fbHi.isEmpty { fbHi = [UInt32](repeating: 0, count: HIRES_W * HIRES_H) }
            if hiresRenderer == nil { hiresRenderer = HiResRenderer(pixarDiorama: pixarDiorama) }
            hiresRenderer!.render(game, &fbHi)
            renderStrip2x(&fbHi, st, hover, activeFlash)
        } else {
            game.screen.present(&fbLo)
            renderStrip(&fbLo, st, hover, activeFlash)
        }
    }

    private func stripState(_ fullscreen: Bool) -> StripState {
        game.stripState(controllerConnected: pad.connected, useController: pad.useController,
                        padStyle: pad.activeStyle(), fullscreen: fullscreen, hires: hiresMode)
    }

    private func dispatch(_ action: StripAction) {
        switch action {
        case .toggleController: pad.toggleMode()
        case .toggleFullscreen: host?.toggleFullscreen()
        case .toggleHiRes:
            setHiRes(!hiresMode)
        default: game.handleStripAction(action, audio)
        }
    }

    private func readGameInput(_ inp: FrameInput) -> InputState {
        var s = InputState()
        s.up = inp.isDown(.up) || inp.isDown(.semicolon)
        s.down = inp.isDown(.down) || inp.isDown(.slash)
        s.left = inp.isDown(.left) || inp.isDown(.z)
        s.right = inp.isDown(.right) || inp.isDown(.x)
        s.spacePressed = inp.isPressed(.space)
        s.returnPressed = inp.isPressed(.enter)
        s.escapePressed = inp.isPressed(.escape)
        s.mapPressed = inp.isPressed(.m)
        s.passwordPressed = inp.isPressed(.p)
        s.restartPressed = inp.isPressed(.r)
        s.soundOnPressed = inp.isPressed(.s)
        s.soundOffPressed = inp.isPressed(.q)
        s.musicOnPressed = inp.isPressed(.d)
        s.musicOffPressed = inp.isPressed(.w)
        return s
    }

    private func handleTextEntryKeys(_ inp: FrameInput) {
        if inp.isPressed(.enter) {
            game.submitText(audio)
            return
        }
        if inp.isPressedRepeat(.backspace) || inp.isPressedRepeat(.delete) {
            game.backspaceText()
            return
        }
        let shift = inp.isDown(.leftShift) || inp.isDown(.rightShift)
        for k in inp.pressedRepeat {
            if let ch = keyToASCII(k, shift) { game.pushTextChar(ch) }
        }
    }
}

/// The character a key types (v1.0's key_to_ascii; UK-style shifted digits).
public func keyToASCII(_ k: Key, _ shift: Bool) -> UnicodeScalar? {
    let letters: [Key] = [.a, .b, .c, .d, .e, .f, .g, .h, .i, .j, .k, .l, .m, .n, .o, .p, .q, .r, .s, .t, .u, .v, .w, .x, .y, .z]
    if let i = letters.firstIndex(of: k) { return UnicodeScalar(UInt8((shift ? 65 : 97) + i)) }
    let digits: [Key] = [.n0, .n1, .n2, .n3, .n4, .n5, .n6, .n7, .n8, .n9]
    if let i = digits.firstIndex(of: k) {
        return shift ? Array(")!\"#$%^&*(".unicodeScalars)[i] : UnicodeScalar(UInt8(48 + i))
    }
    switch k {
    case .space: return " "
    case .minus: return "-"
    case .period: return "."
    case .comma: return ","
    case .slash: return "/"
    case .semicolon: return shift ? ":" : ";"
    default: return nil
    }
}
