// Repton Two's screens, transporters, jigsaw pieces, palettes, rock rolling table, MODE 5 graphics
// and music, read from assets/repton2/repton2.bin exactly as v1.0 did (src/bin/repton2/data.rs).
// Some tables are read at their file offset and some at their memory address less the load
// address ($0D00); both are kept as v1.0 had them.

import Foundation

public let R2_NUM_SCREENS = 16
public let R2_NUM_TRANSPORTERS = 64
public let R2_NUM_PUZZLE_PIECES = 42
public let R2_START_X = 16
public let R2_START_Y = 7

private let R2_LOAD_ADDR = 0x0D00

/// The game's data file, read once.
let R2BIN: [UInt8] = AssetStore.bytes("repton2/repton2.bin")

@inline(__always) private func r2at(_ addr: Int) -> UInt8 { R2BIN[addr - R2_LOAD_ADDR] }

/// Repton Two object IDs (0...31, then 32...73 for the 42 jigsaw pieces).
public enum R2Obj {
    public static let empty0: UInt8 = 0
    public static let empty1: UInt8 = 1
    public static let empty: UInt8 = 2
    public static let earth1: UInt8 = 3
    public static let earth2: UInt8 = 4
    public static let earth3: UInt8 = 5
    public static let diamond: UInt8 = 6
    public static let key: UInt8 = 7
    public static let skull: UInt8 = 8
    /// On screen A the finish; on screens B to P it starts a spirit.
    public static let spiritOrFinish: UInt8 = 9
    public static let statusTrigger: UInt8 = 10
    public static let transporter: UInt8 = 11
    public static let cage: UInt8 = 12
    public static let safe: UInt8 = 13
    public static let rock: UInt8 = 14
    public static let egg: UInt8 = 15
    public static let wallFirst: UInt8 = 16
    public static let firstPuzzle: UInt8 = 32
    public static let reptonMarker: UInt8 = 0xFF

    @inline(__always) public static func isEmpty(_ o: UInt8) -> Bool { o <= empty }
    @inline(__always) public static func isEarth(_ o: UInt8) -> Bool { o >= earth1 && o <= earth3 }
    @inline(__always) public static func isWall(_ o: UInt8) -> Bool { o >= wallFirst && o < firstPuzzle }
    @inline(__always) public static func isPuzzle(_ o: UInt8) -> Bool { o >= firstPuzzle && o < firstPuzzle + 42 }
    @inline(__always) public static func isPassableBySpirit(_ o: UInt8) -> Bool { isEmpty(o) || isEarth(o) }
}

public struct R2Transporter: Equatable {
    public var srcScreen: UInt8 = 0, srcX: UInt8 = 0, srcY: UInt8 = 0
    public var dstScreen: UInt8 = 0, dstX: UInt8 = 0, dstY: UInt8 = 0
    public var used = false
}

public struct R2PuzzlePiece: Equatable {
    public var screen: UInt8 = 0, x: UInt8 = 0, y: UInt8 = 0
    /// Where the piece goes on screen A (10 + dx, 24 + dy).
    public var dstX: UInt8 = 10, dstY: UInt8 = 24
    public var collected = false
}

/// One 32 x 8 strip of a screen (offset byte from 0x1B00).
private func r2DecodeStrip(_ offsetByte: UInt8) -> [UInt8] {
    if offsetByte >= 0x80 { return [UInt8](repeating: offsetByte & 0x1F, count: 256) }
    var out = [UInt8](repeating: R2Obj.empty, count: 256)
    let base = 0x3500 + Int(offsetByte) * 160
    var dst = 0
    for i in stride(from: 0, to: 160, by: 5) {
        let b0 = R2BIN[base + i], b1 = R2BIN[base + i + 1], b2 = R2BIN[base + i + 2]
        let b3 = R2BIN[base + i + 3], b4 = R2BIN[base + i + 4]
        out[dst] = b0 & 0x1F
        out[dst + 1] = ((b1 & 0x03) << 3) | (b0 >> 5)
        out[dst + 2] = (b1 >> 2) & 0x1F
        out[dst + 3] = ((b2 & 0x0F) << 1) | (b1 >> 7)
        out[dst + 4] = ((b3 & 0x01) << 4) | (b2 >> 4)
        out[dst + 5] = (b3 >> 1) & 0x1F
        out[dst + 6] = ((b4 & 0x07) << 2) | (b3 >> 6)
        out[dst + 7] = (b4 >> 3) & 0x1F
        dst += 8
    }
    return out
}

/// All 16 screens as stored, before the transporters and jigsaw pieces are placed.
func r2DecodeAllScreens() -> [[UInt8]] {
    (0 ..< R2_NUM_SCREENS).map { lvl in
        var grid: [UInt8] = []
        grid.reserveCapacity(1024)
        for strip in 0 ..< 4 { grid += r2DecodeStrip(R2BIN[0x1B00 + lvl * 4 + strip]) }
        return grid
    }
}

func r2DecodeTransporters() -> [R2Transporter] {
    (0 ..< R2_NUM_TRANSPORTERS).map { i in
        let p = 0x1B40 + i * 6
        var t = R2Transporter()
        t.srcScreen = R2BIN[p] & 0x0F
        t.srcX = R2BIN[p + 1] & 0x1F
        t.srcY = R2BIN[p + 2] & 0x1F
        t.dstScreen = R2BIN[p + 3] & 0x0F
        t.dstX = R2BIN[p + 4] & 0x1F
        t.dstY = R2BIN[p + 5] & 0x1F
        return t
    }
}

func r2DecodePuzzlePieces() -> [R2PuzzlePiece] {
    (0 ..< R2_NUM_PUZZLE_PIECES).map { i in
        let p = 0x1CF8 + i * 4
        let loc = R2BIN[p + 3]
        var pz = R2PuzzlePiece()
        pz.screen = R2BIN[p] & 0x0F
        pz.x = R2BIN[p + 1] & 0x1F
        pz.y = R2BIN[p + 2] & 0x1F
        pz.dstX = 10 + (loc & 0x0F)
        pz.dstY = 24 + (loc >> 4)
        return pz
    }
}

/// The four colours of screen 0...15.
func r2ScreenPalette(_ screen: Int) -> [UInt8] {
    var pal: [UInt8] = [0, 1, 3, 2]
    switch screen {
    case 0:
        let b = r2at(0x3380)
        pal[Int(b >> 4) & 3] = b & 7
    case 1:
        let b = r2at(0x3381)
        pal[Int(b >> 4) & 3] = b & 7
    case 15:
        let b2 = r2at(0x0EC5 + 2), b3 = r2at(0x0EC5 + 3)
        pal[Int(b2 >> 4) & 3] = b2 & 7
        pal[Int(b3 >> 4) & 3] = b3 & 7
    default:
        let b = r2at(0x0EC5 + (screen & 3))
        pal[Int(b >> 4) & 3] = b & 7
    }
    return pal
}

/// How a rock or egg rolls off an object: 3 either way, 2 left only, 0 right only, 1 not at all.
@inline(__always) func r2Curvedness(_ obj: UInt8) -> UInt8 {
    Int(obj) < 28 ? r2at(0x0E2E + Int(obj)) : 1
}

/// The 8 bytes of MODE 5 cell (px, py) of object `obj`.
func r2LookupSubtileBytes(_ obj: UInt8, _ px: Int, _ py: Int) -> [UInt8] {
    if Int(obj) >= 0x4A { return [UInt8](repeating: 0, count: 8) }
    let idxAddr = 0x2AA0 + Int(obj) * 16 + (py & 3) * 4 + (px & 3)
    let tileIdx = Int(r2at(idxAddr))
    let tileAddr = 0x2F40 + tileIdx * 8
    let off = max(tileAddr - R2_LOAD_ADDR, 0)
    if off + 8 <= R2BIN.count { return Array(R2BIN[off ..< off + 8]) }
    return [UInt8](repeating: 0, count: 8)
}

/// Playing sprites: (memory address, size in cells).
let R2_PLAYING_SPRITES: [(Int, Int)] = [
    (0x38C0, 4), (0x38E0, 4), (0x3900, 4), (0x3920, 2), (0x3930, 2), (0x3BA0, 2), // death 5...0
    (0x3500, 1), (0x3500, 1), (0x3500, 1), // empty
    (0x3060, 4), // cracked egg
    (0x2F40, 2), (0x2F50, 2), (0x2F60, 2), (0x2F70, 2), // spirit 0...3
    (0x3BB0, 2), // meteor
    (0x3860, 4), (0x3880, 4), (0x38A0, 4), // monster newborn, 0, 1
    (0x3800, 4), (0x3820, 4), (0x3840, 4), // Repton look left, standing, look right
    (0x3D00, 4), (0x3D20, 4), // up/down
    (0x3D40, 4), (0x3D60, 4), (0x3D80, 4), (0x3DA0, 4), // right 3...0
    (0x3DC0, 4), (0x3DE0, 4), (0x3E00, 4), (0x3E20, 4), // left 0...3
]

func r2PlayingSpriteCell(_ idx: Int, _ px: Int, _ py: Int) -> [UInt8] {
    let zero = [UInt8](repeating: 0, count: 8)
    if idx >= R2_PLAYING_SPRITES.count { return zero }
    let (base, size) = R2_PLAYING_SPRITES[idx]
    if px >= size || py >= size { return zero }
    let off = max(base + py * 0x140 + px * 8 - R2_LOAD_ADDR, 0)
    if off + 8 <= R2BIN.count { return Array(R2BIN[off ..< off + 8]) }
    return zero
}

@inline(__always) func r2MusicCh2(_ idx: Int) -> UInt8 { r2at(0x0D80 + (idx & 127)) }
@inline(__always) func r2MusicCh3(_ idx: Int) -> UInt8 { r2at(0x0ED8 + (idx & 127)) }
