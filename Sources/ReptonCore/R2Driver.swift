// One 50 Hz frame of Repton Two, as v1.0's main loop ran it (src/bin/bbc_repton2.rs) but without
// the window: Cmd+F, the controller, the keys, the game, the key strip by F-key and mouse, then the
// BBC picture or the Hi-Res one.

import Foundation

public final class ReptonTwoDriver {
    public let game: Repton2Game
    public let pad: Pad
    public let audio: SoundSink
    public weak var host: DriverHost?
    public let pixarDiorama: Bool
    public private(set) var hiresMode = false
    public private(set) var hiresRenderer: R2HiResRenderer?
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
        game = Repton2Game(blockTitle: pixarDiorama)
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

        let padInput = pad.poll(inGame: game.mode == .playing, onPassword: false)

        var kb = R2Input()
        kb.up = inp.isDown(.up) || inp.isDown(.semicolon)
        kb.down = inp.isDown(.down) || inp.isDown(.slash)
        kb.left = inp.isDown(.left) || inp.isDown(.z)
        kb.right = inp.isDown(.right) || inp.isDown(.x)
        kb.spacePressed = inp.isPressed(.space)
        kb.returnPressed = inp.isPressed(.enter)
        kb.escapePressed = inp.isPressed(.escape)
        kb.mapPressed = inp.isPressed(.m)
        kb.savePressed = inp.isPressed(.p)
        kb.restartPressed = inp.isPressed(.r)
        kb.soundOnPressed = inp.isPressed(.s)
        kb.soundOffPressed = inp.isPressed(.q)
        kb.musicOnPressed = inp.isPressed(.d)
        kb.musicOffPressed = inp.isPressed(.w)
        kb.leftPressed = inp.isPressed(.left)
        kb.rightPressed = inp.isPressed(.right)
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
            input.savePressed = pi.passwordPressed || kb.savePressed
            input.restartPressed = pi.restartPressed || kb.restartPressed
        }

        game.tickVsync(input, audio)

        // v1.0 kept these buttons for the mouse below, made before any F-key acted.
        let btns = buildButtons(stripState(fullscreen))
        for (idx, k) in F_KEYS.enumerated() where inp.isPressed(k) && btns[idx].enabled {
            dispatch(btns[idx].action)
            flashBtn = (idx, 8)
        }

        let hover = inp.mouse.flatMap { buttonAt($0.0, $0.1) }
        if inp.mouseDown && !prevMouseDown, let idx = hover, btns[idx].enabled {
            dispatch(btns[idx].action)
            flashBtn = (idx, 8)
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
            if hiresRenderer == nil { hiresRenderer = R2HiResRenderer(pixarDiorama: pixarDiorama) }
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
}
