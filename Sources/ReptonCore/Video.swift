// The BBC Micro MODE 5 screen: 8 KB of screen memory, the 6845 scroll start and a 4-colour
// palette, drawn 3x (6x across) into a 960 x 768 picture. From src/video.rs (v1.0).

import enum BBCFrame.BBCTitle

public let WIN_W = 960
public let GAME_H = 768
public let STRIP_H = 64
public let WIN_H = GAME_H + STRIP_H

private let VIEWPORT_X0 = (WIN_W - 768) / 2

public let BBC_RGB: [UInt32] = [
    0x00000000, 0x00FF0000, 0x0000FF00, 0x00FFFF00, 0x000000FF, 0x00FF00FF, 0x0000FFFF, 0x00FFFFFF,
]

public let COLOUR_MASKS: [UInt8] = [0x00, 0x0F, 0xF0, 0xFF]

public struct BbcScreen {
    public var vram = [UInt8](repeating: 0, count: 8192)
    public var startOffset = 0
    public var palette: [UInt8] = [0, 1, 3, 2]
    public var cursorX = 0
    public var cursorY = 0
    public var colourMask: UInt8 = 0xFF

    public init() {}

    public mutating func clear() {
        for i in 0 ..< 8192 { vram[i] = 0 }
        startOffset = 0
        cursorX = 0
        cursorY = 0
        colourMask = 0xFF
    }

    public mutating func resetDefaultPalette() { palette = [0, 1, 3, 2] }
    public mutating func setLevelPalette(_ physicalCol1: UInt8) { palette = [0, physicalCol1 & 7, 3, 2] }
    public mutating func setR3Palette(_ pal: [UInt8]) { palette = [pal[0] & 7, pal[1] & 7, pal[2] & 7, pal[3] & 7] }
    public mutating func setMinimapPalette() { palette = [0, 1, 3, 6] }

    @inline(__always)
    public func cellOffset(_ x: Int, _ y: Int) -> Int {
        (startOffset + (y & 31) * 256 + (x & 31) * 8) & 0x1FFF
    }

    public mutating func scroll(_ deltaBytes: Int) {
        let v = (startOffset + deltaBytes) % 8192
        startOffset = v < 0 ? v + 8192 : v
    }

    public mutating func drawTileMasked(_ x: Int, _ y: Int, _ tileId: UInt8, _ mask: UInt8) {
        let src = Int(tileId) * 8
        if src + 8 > SPRITE_RAM.count { return }
        let dst = cellOffset(x, y)
        for i in 0 ..< 8 { vram[(dst + i) & 0x1FFF] = SPRITE_RAM[src + i] & mask }
    }

    public mutating func drawTile(_ x: Int, _ y: Int, _ tileId: UInt8) { drawTileMasked(x, y, tileId, 0xFF) }

    public mutating func blankCell(_ x: Int, _ y: Int) {
        let dst = cellOffset(x, y)
        for i in 0 ..< 8 { vram[(dst + i) & 0x1FFF] = 0 }
    }

    public mutating func drawPlayArrow(_ x: Int, _ y: Int, _ colourMask: UInt8) {
        let rows: [UInt8] = [0x88, 0xCC, 0xEE, 0xFF, 0xFF, 0xEE, 0xCC, 0x88]
        let dst = cellOffset(x, y)
        for (i, b) in rows.enumerated() { vram[(dst + i) & 0x1FFF] = b & colourMask }
    }

    public mutating func drawLeftArrow(_ x: Int, _ y: Int, _ colourMask: UInt8) {
        let rows: [UInt8] = [0x11, 0x33, 0x77, 0xFF, 0xFF, 0x77, 0x33, 0x11]
        let dst = cellOffset(x, y)
        for (i, b) in rows.enumerated() { vram[(dst + i) & 0x1FFF] = b & colourMask }
    }

    public mutating func drawRawCell(_ cx: Int, _ cy: Int, _ cell: [UInt8]) {
        let dst = cellOffset(cx, cy)
        for (i, b) in cell.prefix(8).enumerated() { vram[(dst + i) & 0x1FFF] = b }
    }

    public mutating func drawR3Cell(_ cx: Int, _ cy: Int, _ sprite: [UInt8], _ px: Int, _ py: Int) {
        let src = (py * 4 + px) * 8
        let dst = cellOffset(cx, cy)
        for i in 0 ..< 8 { vram[(dst + i) & 0x1FFF] = sprite[src + i] }
    }

    public mutating func drawR3Sprite4x4(_ sx: Int, _ sy: Int, _ sprite: [UInt8]) {
        for py in 0 ..< 4 {
            let cy = sy + py
            if !(0 ..< 32).contains(cy) { continue }
            for px in 0 ..< 4 {
                let cx = sx + px
                if !(0 ..< 32).contains(cx) { continue }
                drawR3Cell(cx, cy, sprite, px, py)
            }
        }
    }

    public mutating func drawMinimapMarker(_ x: Int, _ y: Int, _ bright: Bool) {
        let brightRows: [UInt8] = [0x66, 0xFF, 0xFF, 0xF0, 0xF0, 0xFF, 0xFF, 0x66]
        let dimRows: [UInt8] = [0x60, 0xF0, 0x99, 0x00, 0x00, 0x99, 0xF0, 0x60]
        let pattern = bright ? brightRows : dimRows
        let dst = cellOffset(x, y)
        for (i, b) in pattern.enumerated() { vram[(dst + i) & 0x1FFF] = b }
    }

    public mutating func drawSprite4x4(_ sx: Int, _ sy: Int, _ spriteOffset: Int) {
        for row in 0 ..< 4 {
            let cy = sy + row
            if !(0 ..< 32).contains(cy) { continue }
            let rowSrc = spriteOffset + row * 0x140
            for col in 0 ..< 4 {
                let cx = sx + col
                if !(0 ..< 32).contains(cx) { continue }
                let src = rowSrc + col * 8
                if src + 8 > SPRITE_RAM.count { continue }
                let dst = cellOffset(cx, cy)
                for i in 0 ..< 8 { vram[(dst + i) & 0x1FFF] = SPRITE_RAM[src + i] }
            }
        }
    }

    public mutating func blankSprite4x4(_ sx: Int, _ sy: Int) {
        for row in 0 ..< 4 {
            let cy = sy + row
            if !(0 ..< 32).contains(cy) { continue }
            for col in 0 ..< 4 {
                let cx = sx + col
                if !(0 ..< 32).contains(cx) { continue }
                blankCell(cx, cy)
            }
        }
    }

    public mutating func drawReptonLogo(_ startY: Int) { drawReptonLogoShifted(startY, 0) }

    public mutating func drawReptonLogoShifted(_ startY: Int, _ shiftLeft: Int) {
        colourMask = 0x0F
        for row in 0 ..< 6 {
            for col in shiftLeft ..< 32 {
                let tile = REPTON_LOGO[row * 32 + col]
                drawTileMasked(col - shiftLeft, startY + row, tile, colourMask)
            }
            for col in (32 - shiftLeft) ..< 32 { blankCell(col, startY + row) }
        }
    }

    /// The block-letter title the other games have, in screen memory so that it dissolves with the rest. Each block is
    /// two pixels by four lines, which is square on this screen, so the eight rows fill four character rows.
    /// `rows` is the colour of each row of blocks: 1, 2 or 3.
    public mutating func drawBlockTitle(_ text: String, _ startY: Int, rows: [Int]) {
        let widths = text.map { $0 == " " ? 4 : 8 }
        var x = 64 - (widths.reduce(0, +) - 1)
        for (ch, width) in zip(text, widths) {
            if let glyph = BBCTitle.glyphs[ch] {
                for (r, bits) in glyph.enumerated() {
                    for c in 0 ..< 8 where bits & (0x80 >> UInt8(c)) != 0 {
                        for px in x + c * 2 ..< x + c * 2 + 2 where (0 ..< 128).contains(px) {
                            let bit = 3 - UInt8(px & 3)
                            let value = UInt8(rows[r] & 1) << bit | UInt8(rows[r] >> 1) << (bit + 4)
                            for line in r * 4 ..< r * 4 + 4 {
                                vram[(cellOffset(px >> 2, startY + (line >> 3)) + (line & 7)) & 0x1FFF] |= value
                            }
                        }
                    }
                }
            }
            x += width * 2
        }
    }

    public mutating func drawFinishedBanner() {
        for i in 0 ..< 768 { vram[0x0500 + i] = FINISHED_GFX[i] }
    }

    private mutating func advanceCursor() {
        cursorX += 1
        if cursorX >= 32 {
            cursorX = 0
            cursorY = (cursorY + 1) & 31
        }
    }

    public mutating func printByte(_ ch: UInt8) {
        if ch == 0x0D {
            cursorX = 0
            cursorY = (cursorY + 1) & 31
            return
        }
        if ch >= 0x80 {
            colourMask = COLOUR_MASKS[Int(ch & 3)]
            return
        }
        if (0x20 ... 0x7E).contains(ch) {
            let tile = CHAR_LOOKUP[Int(ch - 0x20)]
            drawTileMasked(cursorX, cursorY, tile, colourMask)
            advanceCursor()
        }
    }

    public mutating func writeBytes(_ x: Int, _ y: Int, _ bytes: [UInt8]) {
        cursorX = x
        cursorY = y
        for b in bytes {
            if b == 0x0D { break }
            printByte(b)
        }
    }

    public mutating func writeStr(_ x: Int, _ y: Int, _ s: String) {
        cursorX = x
        cursorY = y
        for b in s.utf8 { printByte(b) }
    }

    public mutating func writeNumber(_ x: Int, _ y: Int, _ value: UInt32) {
        let v = min(value, 999_999)
        var digits = String(v)
        while digits.count < 6 { digits = "0" + digits }
        cursorX = x
        cursorY = y
        var started = false
        for (i, b) in Array(digits.utf8).enumerated() {
            if b != UInt8(ascii: "0") || i == 5 { started = true }
            if started { printByte(b) }
        }
    }

    public mutating func dissolvePass(_ rng: inout UInt32) {
        for i in 0 ..< 8192 {
            rng = rng &* 1664525 &+ 1013904223
            vram[i] &= UInt8(truncatingIfNeeded: rng >> 16)
        }
    }

    public func present(_ fb: inout [UInt32]) {
        fb.withUnsafeMutableBufferPointer { f in
            for y in 0 ..< GAME_H {
                let r = y * WIN_W
                for x in 0 ..< VIEWPORT_X0 { f[r + x] = 0 }
                for x in (VIEWPORT_X0 + 768) ..< WIN_W { f[r + x] = 0 }
            }
            let pal: [UInt32] = [BBC_RGB[Int(palette[0] & 7)], BBC_RGB[Int(palette[1] & 7)],
                                 BBC_RGB[Int(palette[2] & 7)], BBC_RGB[Int(palette[3] & 7)]]
            var line = [UInt32](repeating: 0, count: 768)
            vram.withUnsafeBufferPointer { v in
                for charRow in 0 ..< 32 {
                    let rowBase = (startOffset + charRow * 256) & 0x1FFF
                    for scan in 0 ..< 8 {
                        let dstY0 = (charRow * 8 + scan) * 3
                        for charCol in 0 ..< 32 {
                            let b = v[(rowBase + charCol * 8 + scan) & 0x1FFF]
                            let p0 = pal[Int(((b >> 6) & 2) | ((b >> 3) & 1))]
                            let p1 = pal[Int(((b >> 5) & 2) | ((b >> 2) & 1))]
                            let p2 = pal[Int(((b >> 4) & 2) | ((b >> 1) & 1))]
                            let p3 = pal[Int(((b >> 3) & 2) | (b & 1))]
                            let x0 = charCol * 24
                            for k in 0 ..< 6 {
                                line[x0 + k] = p0
                                line[x0 + 6 + k] = p1
                                line[x0 + 12 + k] = p2
                                line[x0 + 18 + k] = p3
                            }
                        }
                        for dy in 0 ..< 3 {
                            let dst = (dstY0 + dy) * WIN_W + VIEWPORT_X0
                            for k in 0 ..< 768 { f[dst + k] = line[k] }
                        }
                    }
                }
            }
        }
    }
}
