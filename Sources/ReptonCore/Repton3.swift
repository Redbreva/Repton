// Repton 3 packs: the 9,760-byte BBC files (8 screens of 28 x 24, passwords, time limits, up to 4
// transporters a screen, a 4-colour palette each and 48 sprites), the 18 built-in packs and any
// pack files the player drops into the packs folder. From src/repton3.rs (v1.0).

import Foundation

public let R3_FILE_SIZE = 0x2620
public let R3_NUM_MAPS = 8
public let R3_MAP_W = 28
public let R3_MAP_H = 24
public let R3_NUM_SPRITES = 48

public enum R3Obj {
    public static let ROCK: UInt8 = 0
    public static let DIAMOND: UInt8 = 1
    public static let GROUND1: UInt8 = 2
    public static let GROUND2: UInt8 = 3
    public static let TIME_CAPSULE: UInt8 = 4
    public static let SKULL: UInt8 = 5
    public static let EMPTY: UInt8 = 6
    public static let WALL: UInt8 = 7
    public static let WALL_WEST: UInt8 = 8
    public static let WALL_EAST: UInt8 = 9
    public static let WALL_NORTH: UInt8 = 10
    public static let WALL_SOUTH: UInt8 = 11
    public static let WALL_NW: UInt8 = 12
    public static let WALL_NE: UInt8 = 13
    public static let WALL_SW: UInt8 = 14
    public static let WALL_SE: UInt8 = 15
    public static let FILLED_WALL: UInt8 = 16
    public static let FILLED_NW: UInt8 = 17
    public static let FILLED_NE: UInt8 = 18
    public static let FILLED_SW: UInt8 = 19
    public static let FILLED_SE: UInt8 = 20
    public static let WALL_MIRROR: UInt8 = 21
    public static let SAFE: UInt8 = 22
    public static let CAGE: UInt8 = 23
    public static let EGG: UInt8 = 24
    public static let KEY: UInt8 = 25
    public static let FUNGUS: UInt8 = 26
    public static let TIMEBOMB: UInt8 = 27
    public static let TRANSPORTER: UInt8 = 28
    public static let CROWN: UInt8 = 29
    public static let REPTON: UInt8 = 30
    public static let SPIRIT: UInt8 = 31
    public static let SPIRIT2: UInt8 = 32
    public static let MONSTER: UInt8 = 33
    public static let MONSTER2: UInt8 = 34
    public static let REPTON_LOOK_LEFT: UInt8 = 35
    public static let REPTON_LOOK_RIGHT: UInt8 = 36
    public static let REPTON_RIGHT_1: UInt8 = 37
    public static let REPTON_RIGHT_2: UInt8 = 38
    public static let REPTON_RIGHT_3: UInt8 = 39
    public static let REPTON_RIGHT_4: UInt8 = 40
    public static let REPTON_LEFT_1: UInt8 = 41
    public static let REPTON_LEFT_2: UInt8 = 42
    public static let REPTON_LEFT_3: UInt8 = 43
    public static let REPTON_LEFT_4: UInt8 = 44
    public static let REPTON_UP_1: UInt8 = 45
    public static let REPTON_UP_2: UInt8 = 46
    public static let BROKEN_EGG: UInt8 = 47

    public static func isWall(_ id: UInt8) -> Bool { (WALL ... WALL_MIRROR).contains(id) }
    public static func isEarth(_ id: UInt8) -> Bool { id == GROUND1 || id == GROUND2 }
    public static func isPassableBySpirit(_ id: UInt8) -> Bool { id == EMPTY || id == GROUND1 || id == GROUND2 }
}

public struct Transporter: Equatable {
    public var srcX: UInt8, srcY: UInt8, dstX: UInt8, dstY: UInt8
}

public struct Repton3Level {
    public var password: String
    public var timeLimit: UInt32
    public var palette: [UInt8]
    public var transporters: [Transporter]
    public var tiles: [UInt8]
}

public enum PackCollection: Equatable {
    case repton1, repton3, aroundTheWorld, lifeOfRepton, thruTime, custom

    public var shortLabel: String {
        switch self {
        case .repton1: return "Repton 1"
        case .repton3: return "Repton 3"
        case .aroundTheWorld: return "Around World"
        case .lifeOfRepton: return "Life of Repton"
        case .thruTime: return "Thru' Time"
        case .custom: return "Custom"
        }
    }

    public var fullName: String {
        switch self {
        case .repton1: return "Repton 1"
        case .repton3: return "Repton 3"
        case .aroundTheWorld: return "Around the World"
        case .lifeOfRepton: return "The Life of Repton"
        case .thruTime: return "Repton Thru' Time"
        case .custom: return "Custom Pack"
        }
    }
}

public final class Repton3Pack {
    public let id: String
    public let name: String
    public let collection: PackCollection
    public let levels: [Repton3Level]
    /// 48 sprites of 128 bytes (4 x 4 character cells, 8 bytes a cell).
    public let sprites: [[UInt8]]

    init(id: String, name: String, collection: PackCollection, levels: [Repton3Level], sprites: [[UInt8]]) {
        self.id = id; self.name = name; self.collection = collection; self.levels = levels; self.sprites = sprites
    }

    @inline(__always) private static func bits(_ v: UInt8, _ shift: UInt8, _ len: UInt8) -> UInt8 {
        (v >> shift) & ((1 << len) - 1)
    }

    public static func fromBBCBytes(id: String, name: String, collection: PackCollection, data: [UInt8]) -> Repton3Pack? {
        if data.count != R3_FILE_SIZE { return nil }
        var levels: [Repton3Level] = []
        for i in 0 ..< R3_NUM_MAPS {
            var pw: [UInt8] = []
            for ptr in (i * 8) ..< (i * 8 + 8) {
                let b = data[ptr] ^ UInt8(truncatingIfNeeded: 63 - ptr)
                if b == 0x0D || b == 0 { break }
                if (0x20 ... 0x7E).contains(b) { pw.append(b) }
            }
            let password = pw.isEmpty ? String(UnicodeScalar(UInt8(65 + i))) : String(decoding: pw, as: UTF8.self)
            let tm = 0x0040 + i * 2
            let timeLimit = UInt32(UInt16(data[tm]) | (UInt16(data[tm + 1]) << 8))
            let tr = 0x0060 + i * 16
            var transporters: [Transporter] = []
            for t in 0 ..< 4 {
                let sx = data[tr + t * 4]
                if sx == 0xFF { continue }
                let sy = data[tr + t * 4 + 1], dx = data[tr + t * 4 + 2], dy = data[tr + t * 4 + 3]
                if Int(sx) < R3_MAP_W && Int(sy) < R3_MAP_H && Int(dx) < R3_MAP_W && Int(dy) < R3_MAP_H {
                    transporters.append(Transporter(srcX: sx, srcY: sy, dstX: dx, dstY: dy))
                }
            }
            let pp = 0x00E0 + i * 4
            let palette = [data[pp] & 7, data[pp + 1] & 7, data[pp + 2] & 7, data[pp + 3] & 7]
            var mp = 0x0100 + i * 420
            var tiles = [UInt8](repeating: R3Obj.EMPTY, count: R3_MAP_W * R3_MAP_H)
            for l in stride(from: 0, to: R3_MAP_W * R3_MAP_H, by: 8) {
                let r = Array(data[mp ..< mp + 5])
                mp += 5
                tiles[l] = bits(r[0], 0, 5)
                tiles[l + 1] = (bits(r[1], 0, 2) << 3) | bits(r[0], 5, 3)
                tiles[l + 2] = bits(r[1], 2, 5)
                tiles[l + 3] = (bits(r[2], 0, 4) << 1) | bits(r[1], 7, 1)
                tiles[l + 4] = (bits(r[3], 0, 1) << 4) | bits(r[2], 4, 4)
                tiles[l + 5] = bits(r[3], 1, 5)
                tiles[l + 6] = (bits(r[4], 0, 3) << 2) | bits(r[3], 6, 2)
                tiles[l + 7] = bits(r[4], 3, 5)
            }
            levels.append(Repton3Level(password: password, timeLimit: timeLimit, palette: palette,
                                       transporters: transporters, tiles: tiles))
        }
        var sprites: [[UInt8]] = []
        var sp = 0x0E20
        for _ in 0 ..< R3_NUM_SPRITES {
            sprites.append(Array(data[sp ..< sp + 128]))
            sp += 128
        }
        return Repton3Pack(id: id, name: name, collection: collection, levels: levels, sprites: sprites)
    }
}

public enum GamePack {
    case repton1
    case repton3(Repton3Pack)

    public var id: String {
        switch self {
        case .repton1: return "repton1"
        case let .repton3(p): return p.id
        }
    }

    public var name: String {
        switch self {
        case .repton1: return "Repton 1"
        case let .repton3(p): return p.name
        }
    }

    public var collection: PackCollection {
        switch self {
        case .repton1: return .repton1
        case let .repton3(p): return p.collection
        }
    }

    public var subtitle: String {
        switch self {
        case .repton1: return "Original 12 Screens (A-L)"
        case let .repton3(p):
            switch p.id {
            case "prelude": return "Repton 3 Easy (A-H)"
            case "toccata": return "Repton 3 Medium (A-H)"
            case "finale": return "Repton 3 Hard (A-H)"
            default:
                switch p.collection {
                case .aroundTheWorld: return "Around the World in 40 Screens (A-H)"
                case .lifeOfRepton: return "The Life of Repton (A-H)"
                case .thruTime: return "Repton Thru' Time (A-H)"
                default: return "Repton 3 Pack (A-H)"
                }
            }
        }
    }

    public var numLevels: Int {
        switch self {
        case .repton1: return 12
        case let .repton3(p): return p.levels.count
        }
    }

    public var asRepton3: Repton3Pack? {
        if case let .repton3(p) = self { return p }
        return nil
    }
}

/// Where players can drop extra 9,760-byte Repton 3 pack files.
public func userPacksDir() -> URL? { SaveLocation.repton?.appendingPathComponent("packs", isDirectory: true) }

private let BUILTIN_PACKS: [(String, String, PackCollection)] = [
    ("prelude", "Prelude", .repton3), ("toccata", "Toccata", .repton3), ("finale", "Finale", .repton3),
    ("america", "America", .aroundTheWorld), ("arctic", "Arctic", .aroundTheWorld),
    ("orient", "Orient", .aroundTheWorld), ("oceans", "Oceans", .aroundTheWorld),
    ("africa", "Africa", .aroundTheWorld),
    ("baby", "Baby", .lifeOfRepton), ("school", "School", .lifeOfRepton), ("teens", "Teens", .lifeOfRepton),
    ("work", "Work", .lifeOfRepton), ("oap", "OAP", .lifeOfRepton),
    ("prehistory", "Prehistory", .thruTime), ("egypt", "Egypt", .thruTime), ("victoria", "Victoria", .thruTime),
    ("now", "Now", .thruTime), ("future", "Future", .thruTime),
]

public func loadAllPacks() -> [GamePack] {
    var packs: [GamePack] = [.repton1]
    for (id, name, col) in BUILTIN_PACKS {
        if let p = Repton3Pack.fromBBCBytes(id: id, name: name, collection: col,
                                            data: AssetStore.bytes("repton3/\(id).bbc")) {
            packs.append(.repton3(p))
        }
    }
    let fm = FileManager.default
    if let dir = userPacksDir(), let names = try? fm.contentsOfDirectory(atPath: dir.path) {
        // Rust sorts the full paths; they share the folder, so sort the names by their bytes.
        let files = names.map { dir.appendingPathComponent($0) }.filter { url in
            var isDir: ObjCBool = false
            return fm.fileExists(atPath: url.path, isDirectory: &isDir) && !isDir.boolValue
        }.sorted { Array($0.lastPathComponent.utf8).lexicographicallyPrecedes(Array($1.lastPathComponent.utf8)) }
        for url in files {
            guard let attrs = try? fm.attributesOfItem(atPath: url.path),
                  (attrs[.size] as? NSNumber)?.intValue == R3_FILE_SIZE,
                  let data = fm.contents(atPath: url.path) else { continue }
            let stem = fileStem(url.lastPathComponent)
            let id = String(String.UnicodeScalarView(stem.unicodeScalars.map { c -> UnicodeScalar in
                c.isASCII && (c.properties.isAlphabetic || ("0" ... "9").contains(c))
                    ? UnicodeScalar(UInt8(ascii: c).lowercasedASCII) : "_"
            }))
            if id.isEmpty || packs.contains(where: { $0.id == id }) { continue }
            if let p = Repton3Pack.fromBBCBytes(id: id, name: titleCase(stem), collection: .custom, data: [UInt8](data)) {
                packs.append(.repton3(p))
            }
        }
    }
    return packs
}

/// Rust's Path::file_stem: the name without its last extension; a leading dot is not an extension.
private func fileStem(_ name: String) -> String {
    if name == ".." { return name }
    guard let dot = name.lastIndex(of: "."), dot != name.startIndex else { return name }
    return String(name[..<dot])
}

private extension UInt8 {
    var lowercasedASCII: UInt8 { (65 ... 90).contains(self) ? self + 32 : self }
    var uppercasedASCII: UInt8 { (97 ... 122).contains(self) ? self - 32 : self }
}

private extension UnicodeScalar {
    init(ascii c: UnicodeScalar) { self = c }
}

private extension UInt8 {
    init(ascii c: UnicodeScalar) { self = UInt8(c.value) }
}

private func titleCase(_ raw: String) -> String {
    var out = String.UnicodeScalarView()
    var capNext = true
    for ch in raw.unicodeScalars {
        if ch == "_" || ch == "-" {
            out.append(" ")
            capNext = true
        } else if capNext {
            out.append(ch.isASCII ? UnicodeScalar(UInt8(ch.value).uppercasedASCII) : ch)
            capNext = false
        } else {
            out.append(ch)
        }
    }
    return out.isEmpty ? "Custom Pack" : String(out)
}
