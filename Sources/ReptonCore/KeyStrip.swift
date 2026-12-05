// The 12-key function strip along the bottom of the window, drawn into the frame buffer at 1x or
// 2x. From src/key_strip.rs (v1.0).

private let BG: UInt32 = 0x00141418
private let BORDER: UInt32 = 0x0032323C
private let BTN_BG: UInt32 = 0x0024242E
private let BTN_HOVER: UInt32 = 0x003A3A4E
private let BTN_ACTIVE: UInt32 = 0x009E1818
private let BTN_ACTIVE_HOVER: UInt32 = 0x00C42C2C
private let CAP_RED: UInt32 = 0x00D82828
private let CAP_RED_HOVER: UInt32 = 0x00F44444
private let CAP_DIM: UInt32 = 0x003E3E4A
private let HOVER_OUTLINE: UInt32 = 0x00E8E8F4
private let TEXT_WHITE: UInt32 = 0x00ECECEC
private let TEXT_DIM: UInt32 = 0x00787884

private let PS_CROSS: UInt8 = 0x01
private let PS_CIRCLE: UInt8 = 0x02
private let PS_TRIANGLE: UInt8 = 0x03
private let PS_SQUARE: UInt8 = 0x04
private let COL_PS_CROSS: UInt32 = 0x0068B4FF
private let COL_PS_CIRCLE: UInt32 = 0x00FF7070
private let COL_PS_TRIANGLE: UInt32 = 0x005EE8A4
private let COL_PS_SQUARE: UInt32 = 0x00F484D4

public let NUM_KEYS = 12

public enum StripAction {
    case playSpace, statusReturn, showMap, password, toggleSound, toggleMusic, killRepton, restart
    case toggleController, unused, toggleFullscreen, toggleHiRes
}

public enum PadStyle { case none, xbox, playStation }

public struct StripButton {
    public let keyCap: String, label1: String, label2: String
    public let action: StripAction
    public let enabled: Bool, activeOn: Bool
}

public struct StripState {
    public var soundOn = false, musicOn = false, inGame = false, onStatus = false
    public var canPassword = false, onPassword = false, canMap = false, onMap = false
    public var controllerConnected = false, useController = false
    public var padStyle = PadStyle.none
    public var fullscreen = false, hires = false
    public init() {}
}

public func buildButtons(_ st: StripState) -> [StripButton] {
    let playKey: String, statusKey: String, killKey: String, backKey: String
    switch st.padStyle {
    case .none: playKey = "SPACE"; statusKey = "RETURN"; killKey = "ESCAPE"; backKey = "ESC"
    case .xbox: playKey = "Btn A"; statusKey = "Btn B"; killKey = "LB+RB"; backKey = "Btn B"
    case .playStation: playKey = "Btn \u{01}"; statusKey = "Btn \u{02}"; killKey = "L1+R1"; backKey = "Btn \u{02}"
    }
    let mapKey: String
    if !st.canMap {
        mapKey = "A-H Only"
    } else {
        switch st.padStyle {
        case .none: mapKey = "M"
        case .xbox: mapKey = "Btn Y"
        case .playStation: mapKey = "Btn \u{03}"
        }
    }
    return [
        StripButton(keyCap: "F1", label1: st.inGame ? "Playing" : "Play", label2: playKey, action: .playSpace,
                    enabled: !st.inGame, activeOn: st.inGame),
        StripButton(keyCap: "F2", label1: "Status", label2: statusKey, action: .statusReturn,
                    enabled: st.inGame, activeOn: st.onStatus),
        StripButton(keyCap: "F3", label1: st.onMap ? "Close" : "Map", label2: mapKey, action: .showMap,
                    enabled: (st.onStatus || st.inGame || st.onMap) && st.canMap, activeOn: st.onMap),
        StripButton(keyCap: "F4", label1: st.onPassword ? "Back" : "Password", label2: st.onPassword ? backKey : "P",
                    action: .password, enabled: st.canPassword || st.onPassword, activeOn: st.onPassword),
        StripButton(keyCap: "F5", label1: "Sound", label2: st.soundOn ? "On" : "Off", action: .toggleSound,
                    enabled: true, activeOn: st.soundOn),
        StripButton(keyCap: "F6", label1: "Music", label2: st.musicOn ? "On" : "Off", action: .toggleMusic,
                    enabled: true, activeOn: st.musicOn && st.soundOn),
        StripButton(keyCap: "F7", label1: "Kill", label2: killKey, action: .killRepton, enabled: st.inGame, activeOn: false),
        StripButton(keyCap: "F8", label1: "Restart", label2: "R", action: .restart, enabled: true, activeOn: false),
        StripButton(keyCap: "F9", label1: st.controllerConnected ? "Use" : "No Pad",
                    label2: !st.controllerConnected ? "" : (st.useController ? "Keybd" : "Gamepad"),
                    action: .toggleController, enabled: st.controllerConnected,
                    activeOn: st.controllerConnected && st.useController),
        StripButton(keyCap: "F10", label1: st.fullscreen ? "Window" : "Full", label2: "Cmd-F", action: .toggleFullscreen,
                    enabled: true, activeOn: st.fullscreen),
        StripButton(keyCap: "F11", label1: "", label2: "", action: .unused, enabled: false, activeOn: false),
        StripButton(keyCap: "F12", label1: st.hires ? "BBC" : "Hi-Res", label2: "View", action: .toggleHiRes,
                    enabled: true, activeOn: st.hires),
    ]
}

/// The strip button under a point in 1x frame-buffer coordinates.
public func buttonAt(_ mx: Float, _ my: Float) -> Int? {
    if my < Float(GAME_H) || my >= Float(GAME_H + STRIP_H) || mx < 0 || mx >= Float(WIN_W) { return nil }
    let pad = 6
    let slotW = (WIN_W - pad * 2) / NUM_KEYS
    let mxi = Int(mx)
    let idx = (mxi > pad ? mxi - pad : 0) / max(slotW, 1)
    return idx < NUM_KEYS ? idx : nil
}

public func renderStrip(_ buf: inout [UInt32], _ state: StripState, _ hover: Int?, _ pressed: Int?) {
    renderStripScaled(&buf, WIN_W, GAME_H, 1, state, hover, pressed)
}

public func renderStrip2x(_ buf: inout [UInt32], _ state: StripState, _ hover: Int?, _ pressed: Int?) {
    renderStripScaled(&buf, WIN_W * 2, GAME_H * 2, 2, state, hover, pressed)
}

private func renderStripScaled(_ buf: inout [UInt32], _ stride: Int, _ yBase: Int, _ scale: Int,
                               _ state: StripState, _ hover: Int?, _ pressed: Int?) {
    let btns = buildButtons(state)
    let maxY = yBase + STRIP_H * scale
    fillRectS(&buf, stride, maxY, 0, yBase, WIN_W * scale, STRIP_H * scale, BG)
    fillRectS(&buf, stride, maxY, 0, yBase, WIN_W * scale, scale, BORDER)
    let pad = 6
    let slotW = (WIN_W - pad * 2) / NUM_KEYS
    for (i, b) in btns.enumerated() {
        let bx = (pad + i * slotW + 3) * scale
        let bw = max(slotW - 6, 0) * scale
        let by = yBase + 6 * scale
        let bh = (STRIP_H - 12) * scale
        let isHovered = hover == i && b.enabled
        let bg: UInt32
        if pressed == i {
            bg = BTN_ACTIVE_HOVER
        } else if b.activeOn {
            bg = isHovered ? BTN_ACTIVE_HOVER : BTN_ACTIVE
        } else {
            bg = isHovered ? BTN_HOVER : BTN_BG
        }
        let capCol = !b.enabled ? CAP_DIM : (isHovered ? CAP_RED_HOVER : CAP_RED)
        fillRectS(&buf, stride, maxY, bx, by, bw, bh, bg)
        fillRectS(&buf, stride, maxY, bx, by, bw, 14 * scale, capCol)
        if isHovered {
            fillRectS(&buf, stride, maxY, bx, by, bw, scale, HOVER_OUTLINE)
            fillRectS(&buf, stride, maxY, bx, by + bh - scale, bw, scale, HOVER_OUTLINE)
            fillRectS(&buf, stride, maxY, bx, by, scale, bh, HOVER_OUTLINE)
            fillRectS(&buf, stride, maxY, bx + bw - scale, by, scale, bh, HOVER_OUTLINE)
        }
        let fg = b.enabled ? TEXT_WHITE : TEXT_DIM
        let cx = bx + bw / 2
        drawTextCenteredS(&buf, stride, maxY, scale, b.keyCap, cx, by + 3 * scale, fg)
        if b.label2.isEmpty {
            if !b.label1.isEmpty { drawTextCenteredS(&buf, stride, maxY, scale, b.label1, cx, by + 26 * scale, fg) }
        } else {
            drawTextCenteredS(&buf, stride, maxY, scale, b.label1, cx, by + 20 * scale, fg)
            drawTextCenteredS(&buf, stride, maxY, scale, b.label2, cx, by + 33 * scale, fg)
        }
    }
}

private func fillRectS(_ buf: inout [UInt32], _ stride: Int, _ maxY: Int, _ x0: Int, _ y0: Int, _ w: Int, _ h: Int, _ color: UInt32) {
    let x1 = min(x0 + w, stride)
    let y1 = min(y0 + h, maxY)
    if x0 >= x1 { return }
    if y0 >= y1 { return }
    for y in y0 ..< y1 {
        let base = y * stride
        for x in x0 ..< x1 { buf[base + x] = color }
    }
}

private func drawTextCenteredS(_ buf: inout [UInt32], _ stride: Int, _ maxY: Int, _ scale: Int, _ text: String,
                               _ cx: Int, _ y0: Int, _ color: UInt32) {
    let charW = 8 * scale
    let bytes = Array(text.utf8)
    let w = bytes.count * charW
    let x0 = cx > w / 2 ? cx - w / 2 : 0
    for (i, ch) in bytes.enumerated() {
        let glyph = GLYPHS[ch] ?? [0, 0, 0, 0, 0, 0, 0, 0]
        var chColor = color
        if color == TEXT_WHITE {
            switch ch {
            case PS_CROSS: chColor = COL_PS_CROSS
            case PS_CIRCLE: chColor = COL_PS_CIRCLE
            case PS_TRIANGLE: chColor = COL_PS_TRIANGLE
            case PS_SQUARE: chColor = COL_PS_SQUARE
            default: break
            }
        }
        let gx0 = x0 + i * charW
        for (r, bits) in glyph.enumerated() {
            if bits == 0 { continue }
            let py0 = y0 + r * scale
            if py0 >= maxY { break }
            let py1 = min(py0 + scale, maxY)
            for c in 0 ..< 8 where bits & (0x80 >> c) != 0 {
                let px0 = gx0 + c * scale
                let px1 = min(px0 + scale, stride)
                if px0 < px1 {
                    for py in py0 ..< py1 {
                        let row = py * stride
                        for px in px0 ..< px1 { buf[row + px] = chColor }
                    }
                }
            }
        }
    }
}

/// The strip's 8 x 8 font, with PlayStation button glyphs at 1-4.
private let GLYPHS: [UInt8: [UInt8]] = [
    1: [0x81, 0xC3, 0x66, 0x3C, 0x3C, 0x66, 0xC3, 0x81],
    2: [0x3C, 0x66, 0xC3, 0xC3, 0xC3, 0xC3, 0x66, 0x3C],
    3: [0x18, 0x3C, 0x24, 0x66, 0x42, 0xC3, 0xFF, 0x00],
    4: [0xFF, 0xC3, 0xC3, 0xC3, 0xC3, 0xC3, 0xFF, 0x00],
    43: [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00],
    32: [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    40: [0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00],
    41: [0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00],
    45: [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
    47: [0x06, 0x0C, 0x18, 0x30, 0x60, 0xC0, 0x80, 0x00],
    48: [0x3C, 0x66, 0x6E, 0x76, 0x66, 0x66, 0x3C, 0x00],
    49: [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00],
    50: [0x3C, 0x66, 0x06, 0x1C, 0x30, 0x60, 0x7E, 0x00],
    51: [0x3C, 0x66, 0x06, 0x1C, 0x06, 0x66, 0x3C, 0x00],
    52: [0x0C, 0x1C, 0x3C, 0x6C, 0x7E, 0x0C, 0x0C, 0x00],
    53: [0x7E, 0x60, 0x7C, 0x06, 0x06, 0x66, 0x3C, 0x00],
    54: [0x1C, 0x30, 0x60, 0x7C, 0x66, 0x66, 0x3C, 0x00],
    55: [0x7E, 0x66, 0x0C, 0x18, 0x18, 0x18, 0x18, 0x00],
    56: [0x3C, 0x66, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00],
    57: [0x3C, 0x66, 0x66, 0x3E, 0x06, 0x0C, 0x38, 0x00],
    65: [0x18, 0x3C, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
    66: [0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00],
    67: [0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00],
    68: [0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00],
    69: [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x7E, 0x00],
    70: [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x60, 0x00],
    71: [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3E, 0x00],
    72: [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
    73: [0x3C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
    74: [0x1E, 0x0C, 0x0C, 0x0C, 0x6C, 0x6C, 0x38, 0x00],
    75: [0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00],
    76: [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00],
    77: [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00],
    78: [0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00],
    79: [0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
    80: [0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00],
    81: [0x3C, 0x66, 0x66, 0x66, 0x6A, 0x6C, 0x36, 0x00],
    82: [0x7C, 0x66, 0x66, 0x7C, 0x6C, 0x66, 0x66, 0x00],
    83: [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00],
    84: [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
    85: [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
    86: [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
    87: [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00],
    88: [0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00],
    89: [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00],
    90: [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00],
    97: [0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E, 0x00],
    98: [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x7C, 0x00],
    99: [0x00, 0x00, 0x3C, 0x60, 0x60, 0x60, 0x3C, 0x00],
    100: [0x06, 0x06, 0x3E, 0x66, 0x66, 0x66, 0x3E, 0x00],
    101: [0x00, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C, 0x00],
    102: [0x1C, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x30, 0x00],
    103: [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x3C],
    104: [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00],
    105: [0x18, 0x00, 0x38, 0x18, 0x18, 0x18, 0x3C, 0x00],
    106: [0x0C, 0x00, 0x1C, 0x0C, 0x0C, 0x0C, 0x6C, 0x38],
    107: [0x60, 0x60, 0x66, 0x6C, 0x78, 0x6C, 0x66, 0x00],
    108: [0x38, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
    109: [0x00, 0x00, 0x66, 0x7F, 0x7F, 0x6B, 0x63, 0x00],
    110: [0x00, 0x00, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00],
    111: [0x00, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C, 0x00],
    112: [0x00, 0x00, 0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60],
    113: [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x06],
    114: [0x00, 0x00, 0x7C, 0x66, 0x60, 0x60, 0x60, 0x00],
    115: [0x00, 0x00, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x00],
    116: [0x30, 0x30, 0x7C, 0x30, 0x30, 0x36, 0x1C, 0x00],
    117: [0x00, 0x00, 0x66, 0x66, 0x66, 0x66, 0x3E, 0x00],
    118: [0x00, 0x00, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
    119: [0x00, 0x00, 0x63, 0x6B, 0x7F, 0x7F, 0x36, 0x00],
    120: [0x00, 0x00, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x00],
    121: [0x00, 0x00, 0x66, 0x66, 0x66, 0x3E, 0x06, 0x3C],
    122: [0x00, 0x00, 0x7E, 0x0C, 0x18, 0x30, 0x7E, 0x00],]
