// The Hi-Res picture (F12): 1920 x 1664, twice the 960 x 832 window, drawn from the 128 x 128
// sprite pictures in assets/sprites and the two banners in assets/screens, with walls tinted to
// each screen's colour and all text in Avenir Next. From src/hires.rs (v1.0).

import Foundation

public let HIRES_SCALE = 2
public let HIRES_W = WIN_W * HIRES_SCALE
public let HIRES_GAME_H = GAME_H * HIRES_SCALE
public let HIRES_H = WIN_H * HIRES_SCALE

private let VIEW_X0 = 96 * HIRES_SCALE
private let PLAYFIELD_PX = 768 * HIRES_SCALE
private let OBJ_PX = 96 * HIRES_SCALE
private let TILE_PX = 24 * HIRES_SCALE
private let WALL_COUNT = 0x17

struct ClipRect {
    var x0: Int, y0: Int, x1: Int, y1: Int
}

private let FULL_CLIP = ClipRect(x0: 0, y0: 0, x1: HIRES_W, y1: HIRES_GAME_H)

/// A picture ready to draw: packed 0x00RRGGBB when every pixel is opaque, else RGBA to blend.
final class Sprite {
    let w: Int, h: Int
    let opaque: [UInt32]?
    let rgba: [UInt8]

    init(_ img: RgbaImage) {
        w = img.w
        h = img.h
        var allOpaque = true
        for p in 0 ..< img.w * img.h where img.px[p * 4 + 3] != 255 { allOpaque = false; break }
        if allOpaque {
            opaque = (0 ..< img.w * img.h).map { p in
                UInt32(img.px[p * 4]) << 16 | UInt32(img.px[p * 4 + 1]) << 8 | UInt32(img.px[p * 4 + 2])
            }
            rgba = []
        } else {
            opaque = nil
            rgba = img.px
        }
    }

    /// The frame buffer is HIRES_W pixels wide.
    func blitClipped(_ fb: inout [UInt32], _ dx0: Int, _ dy0: Int, _ clip: ClipRect) {
        let sxS = max(clip.x0 - dx0, 0), syS = max(clip.y0 - dy0, 0)
        let sxE = max(min(clip.x1 - dx0, w), 0), syE = max(min(clip.y1 - dy0, h), 0)
        if sxS >= sxE || syS >= syE { return }
        let span = sxE - sxS
        let dxS = dx0 + sxS
        fb.withUnsafeMutableBufferPointer { f in
            if let packed = opaque {
                packed.withUnsafeBufferPointer { s in
                    for sy in syS ..< syE {
                        let src = sy * w + sxS
                        let dst = (dy0 + sy) * HIRES_W + dxS
                        for k in 0 ..< span { f[dst + k] = s[src + k] }
                    }
                }
            } else {
                rgba.withUnsafeBufferPointer { s in
                    for sy in syS ..< syE {
                        let dstRow = (dy0 + sy) * HIRES_W
                        let srcRow = sy * w
                        for sx in sxS ..< sxE {
                            let i = (srcRow + sx) * 4
                            let a = UInt32(s[i + 3])
                            if a == 0 { continue }
                            let di = dstRow + dx0 + sx
                            let pr = UInt32(s[i]), pg = UInt32(s[i + 1]), pb = UInt32(s[i + 2])
                            if a == 255 {
                                f[di] = pr << 16 | pg << 8 | pb
                            } else {
                                let inv = 255 - a
                                let d = f[di]
                                let r = min((pr * a + ((d >> 16) & 0xFF) * inv) / 255, 255)
                                let g = min((pg * a + ((d >> 8) & 0xFF) * inv) / 255, 255)
                                let b = min((pb * a + (d & 0xFF) * inv) / 255, 255)
                                f[di] = r << 16 | g << 8 | b
                            }
                        }
                    }
                }
            }
        }
    }
}

private let OBJECT_FILES = [
    "wall_brick_tl", "wall_brick_tr", "wall_brick_bl", "wall_brick_br", "wall_brick_l", "wall_brick_r",
    "wall_brick_t", "wall_brick_b", "wall_brick_center", "wall_solid_tl", "wall_solid_tr", "wall_solid_bl",
    "wall_solid_br", "wall_solid_l", "wall_solid_r", "wall_solid_t", "wall_solid_b", "wall_solid_center",
    "wall_yellow_bricks", "wall_four_circles", "wall_two_ovals_v", "wall_two_ovals_h", "wall_brick_block",
    "safe", "earth_1", "earth_2", "earth_mesh", "key", "egg", "rock", "diamond",
]

private let REPTON_FILES = [
    "repton_climb_left", "repton_climb_right", "repton_walk_right_1", "repton_walk_right_2",
    "repton_walk_right_3", "repton_walk_right_4", "repton_walk_left_1", "repton_walk_left_2",
    "repton_walk_left_3", "repton_walk_left_4", "repton_stand", "repton_stand_look_right",
    "repton_stand_look_left", "explosion_big", "explosion_medium", "explosion_small",
]

/// Pixel-level drawing shared by the two games' Hi-Res pictures (logical 960 x 768 coordinates).
enum HiResDraw {
    static func fillBackdropGradient(_ fb: inout [UInt32], _ top: [UInt8], _ bot: [UInt8]) {
        fb.withUnsafeMutableBufferPointer { f in
            for y in 0 ..< HIRES_GAME_H {
                let t = Float(y) / Float(HIRES_GAME_H - 1)
                let r = UInt32(Float(top[0]) * (1.0 - t) + Float(bot[0]) * t)
                let g = UInt32(Float(top[1]) * (1.0 - t) + Float(bot[1]) * t)
                let b = UInt32(Float(top[2]) * (1.0 - t) + Float(bot[2]) * t)
                let col = r << 16 | g << 8 | b
                for x in 0 ..< HIRES_W { f[y * HIRES_W + x] = col }
            }
        }
    }

    static func fillRect(_ fb: inout [UInt32], _ x0: Int, _ y0: Int, _ w: Int, _ h: Int, _ col: UInt32) {
        let sx0 = min(x0 * HIRES_SCALE, HIRES_W), sy0 = min(y0 * HIRES_SCALE, HIRES_GAME_H)
        let sx1 = min((x0 + w) * HIRES_SCALE, HIRES_W), sy1 = min((y0 + h) * HIRES_SCALE, HIRES_GAME_H)
        if sx0 >= sx1 { return }
        fb.withUnsafeMutableBufferPointer { f in
            for y in sy0 ..< max(sy1, sy0) {
                for x in sx0 ..< sx1 { f[y * HIRES_W + x] = col }
            }
        }
    }

    static func strokeRect(_ fb: inout [UInt32], _ x0: Int, _ y0: Int, _ w: Int, _ h: Int, _ col: UInt32) {
        fillRect(&fb, x0, y0, w, 2, col)
        fillRect(&fb, x0, y0 + max(h - 2, 0), w, 2, col)
        fillRect(&fb, x0, y0, 2, h, col)
        fillRect(&fb, x0 + max(w - 2, 0), y0, 2, h, col)
    }

    static func drawPlayTriangle(_ fb: inout [UInt32], _ x0: Int, _ y0: Int, _ w: Int, _ h: Int, _ col: UInt32) {
        let px0 = x0 * HIRES_SCALE, py0 = y0 * HIRES_SCALE
        let pw = w * HIRES_SCALE, ph = h * HIRES_SCALE
        let mid = Float(ph) * 0.5
        for dy in 0 ..< ph {
            let y = py0 + dy
            if y >= HIRES_GAME_H { break }
            let dist = abs((Float(dy) + 0.5) - mid)
            let frac = min(max(1.0 - dist / max(mid, 1.0), 0.0), 1.0)
            let span = Int((frac * Float(pw)).rounded())
            if span > 0 {
                let rx1 = min(px0 + span, HIRES_W)
                for x in px0 ..< max(rx1, px0) { fb[y * HIRES_W + x] = col }
            }
        }
    }

    static func darken(_ fb: inout [UInt32], _ keep: UInt32) {
        fb.withUnsafeMutableBufferPointer { f in
            for i in 0 ..< HIRES_W * HIRES_GAME_H {
                let p = f[i]
                f[i] = (((p >> 16) & 0xFF) * keep / 255) << 16 | (((p >> 8) & 0xFF) * keep / 255) << 8 | ((p & 0xFF) * keep / 255)
            }
        }
    }

    /// Generates a seamless 192x192 recessed cavern flagstone backdrop tile for miniature-diorama mode.
    static func makeCavernBackdrop(size: Int = OBJ_PX) -> Sprite {
        var px = [UInt8](repeating: 255, count: size * size * 4)
        let stoneW = size / 2
        let stoneH = size / 4
        for y in 0 ..< size {
            let row = y / stoneH
            let ly = y % stoneH
            let offsetX = (row % 2 == 1) ? stoneW / 2 : 0
            for x in 0 ..< size {
                let sx = (x + offsetX) % size
                let col = sx / stoneW
                let lx = sx % stoneW

                // Deterministic per-stone mineral tint
                var seed = UInt32(truncatingIfNeeded: row &* 73856093 ^ col &* 19349663 ^ 0x5A3C19)
                seed = seed &* 1664525 &+ 1013904223
                let tone = Float(seed & 0xFF) / 255.0
                seed = seed &* 1664525 &+ 1013904223
                let warmShift = (Float(seed & 0xFF) / 255.0 - 0.5) * 4.0

                // Subtle organic grain
                var n = UInt32(truncatingIfNeeded: (x &* 374761393) &+ (y &* 668265263))
                n = (n ^ (n >> 13)) &* 1274126177
                let grain = (Float(n & 0xFF) / 255.0 - 0.5) * 5.0

                var r = 18.0 + tone * 8.0 + warmShift + grain
                var g = 25.0 + tone * 9.0 + grain
                var b = 42.0 + tone * 12.0 - warmShift * 0.6 + grain

                // Subtle recessed mortar seams and soft bevel catchlights
                if ly < 2 || lx < 2 {
                    r *= 0.62; g *= 0.64; b *= 0.68
                } else if ly == 2 || lx == 2 {
                    r += 5.0; g += 6.0; b += 8.0
                } else if ly >= stoneH - 2 || lx >= stoneW - 2 {
                    r *= 0.78; g *= 0.80; b *= 0.84
                }

                let i = (y * size + x) * 4
                px[i] = UInt8(min(max(r, 0), 255))
                px[i + 1] = UInt8(min(max(g, 0), 255))
                px[i + 2] = UInt8(min(max(b, 0), 255))
                px[i + 3] = 255
            }
        }
        return Sprite(RgbaImage(w: size, h: size, px: px))
    }

    /// Generates a soft oval contact drop shadow sprite centered near the bottom of an object cell.
    static func makeContactShadow(size: Int = OBJ_PX) -> Sprite {
        var px = [UInt8](repeating: 0, count: size * size * 4)
        let cx = Float(size) * 0.5
        let cy = Float(size) * 0.86
        let rx = Float(size) * 0.36
        let ry = Float(size) * 0.13
        for y in 0 ..< size {
            let dy = (Float(y) - cy) / ry
            if abs(dy) > 1.0 { continue }
            for x in 0 ..< size {
                let dx = (Float(x) - cx) / rx
                let d2 = dx * dx + dy * dy
                if d2 >= 1.0 { continue }
                let falloff = (1.0 - d2) * (1.0 - d2)
                let a = UInt8(min(max(falloff * 128.0, 0), 255))
                let i = (y * size + x) * 4
                px[i] = 4; px[i + 1] = 6; px[i + 2] = 12; px[i + 3] = a
            }
        }
        return Sprite(RgbaImage(w: size, h: size, px: px))
    }

    /// Darkens a clipped rectangular region using a directional ambient-occlusion ramp (top-down or left-right).
    static func applyEdgeAO(_ fb: inout [UInt32], _ dx0: Int, _ dy0: Int, _ w: Int, _ h: Int,
                            horizontal: Bool, _ clip: ClipRect) {
        let sx0 = max(dx0, clip.x0), sy0 = max(dy0, clip.y0)
        let sx1 = min(dx0 + w, clip.x1), sy1 = min(dy0 + h, clip.y1)
        if sx0 >= sx1 || sy0 >= sy1 { return }
        fb.withUnsafeMutableBufferPointer { f in
            for y in sy0 ..< sy1 {
                let row = y * HIRES_W
                let tY = Float(y - dy0) / Float(max(h, 1))
                for x in sx0 ..< sx1 {
                    let t = horizontal ? Float(x - dx0) / Float(max(w, 1)) : tY
                    let fall = (1.0 - t) * (1.0 - t)
                    let keep = UInt32(255.0 * (1.0 - 0.36 * fall))
                    let p = f[row + x]
                    f[row + x] = (((p >> 16) & 0xFF) * keep / 255) << 16
                        | (((p >> 8) & 0xFF) * keep / 255) << 8
                        | ((p & 0xFF) * keep / 255)
                }
            }
        }
    }

    /// Draws the tiled cavern flagstone backdrop scrolled by pixel offset `(offX, offY)` inside `clip`.
    static func fillCavernBackdrop(_ fb: inout [UInt32], _ tile: Sprite, offX: Int, offY: Int, _ clip: ClipRect) {
        guard let packed = tile.opaque else { return }
        let tw = tile.w, th = tile.h
        let baseX = ((offX % tw) + tw) % tw
        let baseY = ((offY % th) + th) % th
        fb.withUnsafeMutableBufferPointer { f in
            packed.withUnsafeBufferPointer { s in
                for y in clip.y0 ..< clip.y1 {
                    let sy = (y - clip.y0 + baseY) % th
                    let srcRow = sy * tw
                    let dstRow = y * HIRES_W
                    // The rest of the first tile, then a tile at a time
                    var x = clip.x0, sx = baseX
                    while x < clip.x1 {
                        let n = min(tw - sx, clip.x1 - x)
                        for k in 0 ..< n { f[dstRow + x + k] = s[srcRow + sx + k] }
                        x += n
                        sx = 0
                    }
                }
            }
        }
    }

    /// Generates a glowing fiery radial meteor orb sprite for Repton Two diorama mode.
    static func makeMeteorSprite(size: Int = 64) -> Sprite {
        var px = [UInt8](repeating: 0, count: size * size * 4)
        let c = Float(size) * 0.5
        for y in 0 ..< size {
            for x in 0 ..< size {
                let dx = (Float(x) + 0.5 - c) / c
                let dy = (Float(y) + 0.5 - c) / c
                let dist = sqrtf(dx * dx + dy * dy)
                if dist >= 1.0 { continue }
                let core = max(0.0, 1.0 - dist / 0.38)
                let mid = max(0.0, 1.0 - dist / 0.68)
                let glow = (1.0 - dist) * (1.0 - dist)
                let r = min(255.0, 255.0 * (0.95 * glow + 0.3 * core))
                let g = min(255.0, 255.0 * (0.36 * mid + 0.64 * core * core))
                let b = min(255.0, 255.0 * (0.06 * glow + 0.85 * core * core * core))
                let a = min(255.0, 255.0 * (glow * 0.85 + core * 0.35))
                let i = (y * size + x) * 4
                px[i] = UInt8(r); px[i + 1] = UInt8(g); px[i + 2] = UInt8(b); px[i + 3] = UInt8(a)
            }
        }
        return Sprite(RgbaImage(w: size, h: size, px: px))
    }
}

/// Repton walking, four steps each way: away from the player (up the screen), towards them (down it), left and right.
struct ReptonPaces {
    enum Way { case up, down, left, right }
    private let up, down, left, right: [Sprite]
    private let away, facing, lookLeft, lookRight: Sprite

    init() {
        func load(_ name: String) -> Sprite {
            Sprite(RgbaImage.load("sprites/repton_\(name).png", preferPixar: true).scaled(OBJ_PX, OBJ_PX))
        }
        func walk(_ way: String) -> [Sprite] { (1 ... 4).map { load("walk_\(way)_\($0)") } }
        up = walk("up"); down = walk("down"); left = walk("left"); right = walk("right")
        away = load("stand_away"); facing = load("stand")
        lookLeft = load("stand_look_left"); lookRight = load("stand_look_right")
    }

    /// The picture for a step of the walk (they run forwards as the number rises), or standing when there is none.
    func sprite(_ way: Way, step: Int?) -> Sprite {
        switch way {
        case .up: return step.map { up[$0 & 3] } ?? away
        case .down: return step.map { down[$0 & 3] } ?? facing
        case .left: return step.map { left[$0 & 3] } ?? lookLeft
        case .right: return step.map { right[$0 & 3] } ?? lookRight
        }
    }

    /// The picture for the first game's pose, or nil if it is not a walk. Its poses 0 and 1 are the BBC's climb, used for
    /// both up and down the screen, and 2 to 9 its walks, which run forwards and then backwards.
    func sprite(_ game: ReptonGame) -> Sprite? {
        let x = Int(game.viewX >> 1), y = Int(game.viewY >> 1)
        switch game.reptonPose {
        case 0, 1:
            let isUp = game.lastVertDir > 0
            return sprite(isUp ? .up : .down, step: game.vertDir == 0 ? nil : isUp ? -y : y)
        case 2 ... 5: return sprite(.right, step: game.horizDir == 0 ? nil : x)
        case 6 ... 9: return sprite(.left, step: game.horizDir == 0 ? nil : -x)
        default: return nil
        }
    }
}

public final class HiResRenderer {
    public let pixarDiorama: Bool
    private let wallVariants: [[Sprite]]
    private let sharedObjects: [Sprite]
    private let minimapObjects: [Sprite]
    private let minimapRepton: Sprite
    private let reptonPoses: [Sprite]
    private let reptonPaces: ReptonPaces?
    private let eggCracked, monsterStand, monsterLeft, monsterRight: Sprite
    private let r3Spirit1, r3Spirit2, r3Cage, r3Fungus, r3Transporter, r3Skull, r3Timebomb: Sprite
    private let r3Crown, r3TimeCapsule, r3WallMirror: Sprite
    private let r3MmCage, r3MmFungus, r3MmTransporter, r3MmSkull, r3MmTimebomb, r3MmCrown: Sprite
    private let r3MmTimeCapsule, r3MmWallMirror: Sprite
    private let logoBanner, finishedBanner: Sprite
    private let cavernBackdrop: Sprite?
    private let contactShadow: Sprite?
    private let font = MacFontRenderer()

    public init(pixarDiorama: Bool = false) {
        self.pixarDiorama = pixarDiorama
        let decoded = OBJECT_FILES.map { RgbaImage.load("sprites/\($0).png", preferPixar: pixarDiorama) }
        minimapObjects = decoded.map { Sprite($0.scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE)) }
        let baseWalls = decoded[..<WALL_COUNT].map { $0.scaled(OBJ_PX, OBJ_PX) }
        sharedObjects = decoded[WALL_COUNT...].map { Sprite($0.scaled(OBJ_PX, OBJ_PX)) }
        wallVariants = [UInt8(1), 4, 5, 6].map { phys in baseWalls.map { Sprite($0.tintedForLevelColour(phys)) } }

        var mmRepton: Sprite?
        var poses: [Sprite] = []
        for (i, name) in REPTON_FILES.enumerated() {
            let raw = RgbaImage.load("sprites/\(name).png", preferPixar: pixarDiorama)
            if i == 10 { mmRepton = Sprite(raw.scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE)) }
            poses.append(Sprite(raw.scaled(OBJ_PX, OBJ_PX)))
        }
        reptonPoses = poses
        reptonPaces = pixarDiorama ? ReptonPaces() : nil
        minimapRepton = mmRepton!

        func scaled(_ name: String) -> Sprite {
            Sprite(RgbaImage.load("sprites/\(name).png", preferPixar: pixarDiorama).scaled(OBJ_PX, OBJ_PX))
        }
        eggCracked = scaled("egg_cracked")
        monsterStand = scaled("monster_standing")
        monsterLeft = scaled("monster_left_hand")
        monsterRight = scaled("monster_right_hand")

        // The traces are compared with v1.0, so they keep its picture.
        let logo = RgbaImage.load(pixarDiorama ? "screens/repton_title.png" : "screens/repton_logo.png")
        logoBanner = Sprite(logo.scaled(768 * HIRES_SCALE, 192 * HIRES_SCALE))
        let fin = RgbaImage.load("screens/repton_finished.png")
        finishedBanner = Sprite(fin.scaled(fin.w * HIRES_SCALE, fin.h * HIRES_SCALE))

        func pair(_ name: String) -> (Sprite, Sprite) {
            let img = RgbaImage.load("sprites/\(name).png", preferPixar: pixarDiorama)
            let mm = Sprite(img.scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE))
            return (Sprite(img.scaled(OBJ_PX, OBJ_PX)), mm)
        }
        r3Spirit1 = pair("r3_spirit_1").0
        r3Spirit2 = pair("r3_spirit_2").0
        (r3Cage, r3MmCage) = pair("r3_cage")
        (r3Fungus, r3MmFungus) = pair("r3_fungus")
        (r3Transporter, r3MmTransporter) = pair("r3_transporter")
        (r3Skull, r3MmSkull) = pair("r3_skull")
        (r3Timebomb, r3MmTimebomb) = pair("r3_timebomb")
        (r3Crown, r3MmCrown) = pair("r3_crown")
        (r3TimeCapsule, r3MmTimeCapsule) = pair("r3_time_capsule")
        (r3WallMirror, r3MmWallMirror) = pair("r3_wall_mirror")

        if pixarDiorama {
            cavernBackdrop = HiResDraw.makeCavernBackdrop()
            contactShadow = HiResDraw.makeContactShadow()
        } else {
            cavernBackdrop = nil
            contactShadow = nil
        }
    }

    private func objectSprite(_ variant: Int, _ obj: Int) -> Sprite {
        obj < WALL_COUNT ? wallVariants[variant][obj] : sharedObjects[obj - WALL_COUNT]
    }

    private static func variantForColour(_ phys: UInt8) -> Int {
        switch phys {
        case 4: return 1
        case 5: return 2
        case 6: return 3
        default: return 0
        }
    }

    private func r3ObjectSprite(_ v: Int, _ obj: UInt8) -> Sprite? {
        switch obj {
        case R3Obj.ROCK: return objectSprite(v, 0x1D)
        case R3Obj.DIAMOND: return objectSprite(v, 0x1E)
        case R3Obj.GROUND1: return objectSprite(v, 0x18)
        case R3Obj.GROUND2: return objectSprite(v, 0x19)
        case R3Obj.TIME_CAPSULE: return r3TimeCapsule
        case R3Obj.SKULL: return r3Skull
        case R3Obj.EMPTY: return nil
        case R3Obj.WALL: return objectSprite(v, 0x08)
        case R3Obj.WALL_WEST: return objectSprite(v, 0x04)
        case R3Obj.WALL_EAST: return objectSprite(v, 0x05)
        case R3Obj.WALL_NORTH: return objectSprite(v, 0x06)
        case R3Obj.WALL_SOUTH: return objectSprite(v, 0x07)
        case R3Obj.WALL_NW: return objectSprite(v, 0x00)
        case R3Obj.WALL_NE: return objectSprite(v, 0x01)
        case R3Obj.WALL_SW: return objectSprite(v, 0x02)
        case R3Obj.WALL_SE: return objectSprite(v, 0x03)
        case R3Obj.FILLED_WALL: return objectSprite(v, 0x11)
        case R3Obj.FILLED_NW: return objectSprite(v, 0x09)
        case R3Obj.FILLED_NE: return objectSprite(v, 0x0A)
        case R3Obj.FILLED_SW: return objectSprite(v, 0x0B)
        case R3Obj.FILLED_SE: return objectSprite(v, 0x0C)
        case R3Obj.WALL_MIRROR: return r3WallMirror
        case R3Obj.SAFE: return objectSprite(v, 0x17)
        case R3Obj.CAGE: return r3Cage
        case R3Obj.EGG: return objectSprite(v, 0x1C)
        case R3Obj.KEY: return objectSprite(v, 0x1B)
        case R3Obj.FUNGUS: return r3Fungus
        case R3Obj.TIMEBOMB: return r3Timebomb
        case R3Obj.TRANSPORTER: return r3Transporter
        case R3Obj.CROWN: return r3Crown
        default: return nil
        }
    }

    private func r3MinimapSprite(_ obj: UInt8) -> Sprite? {
        switch obj {
        case R3Obj.ROCK: return minimapObjects[0x1D]
        case R3Obj.DIAMOND: return minimapObjects[0x1E]
        case R3Obj.GROUND1: return minimapObjects[0x18]
        case R3Obj.GROUND2: return minimapObjects[0x19]
        case R3Obj.TIME_CAPSULE: return r3MmTimeCapsule
        case R3Obj.SKULL: return r3MmSkull
        case R3Obj.EMPTY: return nil
        case R3Obj.WALL ... R3Obj.WALL_SE: return minimapObjects[0x08]
        case R3Obj.FILLED_WALL ... R3Obj.FILLED_SE: return minimapObjects[0x11]
        case R3Obj.WALL_MIRROR: return r3MmWallMirror
        case R3Obj.SAFE: return minimapObjects[0x17]
        case R3Obj.CAGE: return r3MmCage
        case R3Obj.EGG: return minimapObjects[0x1C]
        case R3Obj.KEY: return minimapObjects[0x1B]
        case R3Obj.FUNGUS: return r3MmFungus
        case R3Obj.TIMEBOMB: return r3MmTimebomb
        case R3Obj.TRANSPORTER: return r3MmTransporter
        case R3Obj.CROWN: return r3MmCrown
        default: return nil
        }
    }

    public func render(_ game: ReptonGame, _ fb: inout [UInt32]) {
        switch game.mode {
        case .status, .introMusic: renderStatus(game, &fb)
        case .playing: renderPlayfield(game, &fb, 32)
        case let .levelDraw(row): renderPlayfield(game, &fb, row)
        case .outOfTime:
            renderPlayfield(game, &fb, 32)
            drawOverlayBanner(&fb, "Out of time!", 0x00FF_E248)
        case .dying: renderPlayfield(game, &fb, 32)
        case let .dissolve(passesLeft, _):
            renderPlayfield(game, &fb, 32)
            HiResDraw.darken(&fb, min(UInt32(passesLeft) * 18, 255))
        case .miniMap: renderMinimap(game, &fb)
        case .passwordEntry: renderPassword(game, &fb)
        case .highScoreEntry: renderHighScoreEntry(game, &fb)
        case .highScoreTable: renderHighScoreTable(game, &fb)
        case .completed: renderCompleted(game, &fb)
        }
    }

    /// CoreText text at logical 960 x 768 coordinates, drawn at 2x.
    private func text(_ fb: inout [UInt32], _ x: Int, _ y: Int, _ s: String, _ st: TextStyle) {
        var style = st
        style.size *= Float(HIRES_SCALE)
        font.drawText(&fb, HIRES_W, HIRES_GAME_H, x * HIRES_SCALE, y * HIRES_SCALE, s, style)
    }

    private func renderPlayfield(_ game: ReptonGame, _ fb: inout [UInt32], _ visibleRows: Int) {
        let margin = VIEW_X0
        fb.withUnsafeMutableBufferPointer { f in
            for y in 0 ..< HIRES_GAME_H {
                for x in 0 ..< margin { f[y * HIRES_W + x] = 0x000E_111A }
                for x in (margin + PLAYFIELD_PX) ..< HIRES_W { f[y * HIRES_W + x] = 0x000E_111A }
            }
        }
        HiResDraw.fillRect(&fb, 94, 0, 2, GAME_H, 0x003A_4258)
        HiResDraw.fillRect(&fb, 96 + 768, 0, 2, GAME_H, 0x003A_4258)
        HiResDraw.fillRect(&fb, 96, 0, 768, GAME_H, game.isFlashingWhite ? 0x00F2_F5FF : 0x0014_1B2D)

        let (vxU8, vyU8) = game.viewPos
        let vx = Int(Int8(bitPattern: vxU8)), vy = Int(Int8(bitPattern: vyU8))
        let clip = ClipRect(x0: VIEW_X0, y0: 0, x1: VIEW_X0 + PLAYFIELD_PX, y1: min(visibleRows, 32) * TILE_PX)
        if pixarDiorama, let bg = cavernBackdrop, !game.isFlashingWhite {
            HiResDraw.fillCavernBackdrop(&fb, bg, offX: vx * TILE_PX, offY: vy * TILE_PX, clip)
        }
        let map = game.map
        let isR3 = game.isRepton3
        let v = Self.variantForColour(game.currentWallColour())
        func floorDiv4(_ a: Int) -> Int { a >= 0 ? a / 4 : -((-a + 3) / 4) }
        func isWall(_ ox: Int, _ oy: Int) -> Bool {
            guard (0 ..< 32).contains(ox) && (0 ..< 32).contains(oy) else { return true }
            let o = map[oy * 32 + ox]
            if isR3 {
                return (o >= R3Obj.WALL && o <= R3Obj.WALL_SE)
                    || (o >= R3Obj.FILLED_WALL && o <= R3Obj.FILLED_SE)
                    || o == R3Obj.WALL_MIRROR
            }
            return o < UInt8(WALL_COUNT)
        }
        func needsShadow(_ obj: UInt8) -> Bool {
            if isR3 {
                return obj == R3Obj.ROCK || obj == R3Obj.DIAMOND || obj == R3Obj.EGG || obj == R3Obj.KEY
                    || obj == R3Obj.SKULL || obj == R3Obj.CROWN || obj == R3Obj.TIME_CAPSULE
            }
            return obj == 0x1D || obj == 0x1E || obj == 0x1C || obj == 0x1B
        }
        let oxMin = floorDiv4(vx) - 1, oxMax = floorDiv4(vx + 31) + 1
        let oyMin = floorDiv4(vy) - 1, oyMax = floorDiv4(vy + 31) + 1
        let shadow = pixarDiorama ? contactShadow : nil
        for oy in oyMin ... oyMax {
            for ox in oxMin ... oxMax {
                let sx = VIEW_X0 + (ox * 4 - vx) * TILE_PX
                let sy = (oy * 4 - vy) * TILE_PX
                let inside = (0 ..< 32).contains(ox) && (0 ..< 32).contains(oy)
                let rawObj = inside ? map[oy * 32 + ox] : (isR3 ? R3Obj.WALL : 0x16)
                if let sh = shadow, !isWall(ox, oy) {
                    if isWall(ox, oy - 1) {
                        HiResDraw.applyEdgeAO(&fb, sx, sy, OBJ_PX, 26, horizontal: false, clip)
                    }
                    if isWall(ox - 1, oy) {
                        HiResDraw.applyEdgeAO(&fb, sx, sy, 26, OBJ_PX, horizontal: true, clip)
                    }
                    if needsShadow(rawObj) {
                        sh.blitClipped(&fb, sx, sy, clip)
                    }
                }
                if isR3 {
                    r3ObjectSprite(v, rawObj)?.blitClipped(&fb, sx, sy, clip)
                } else {
                    if rawObj >= 31 { continue }
                    objectSprite(v, Int(rawObj)).blitClipped(&fb, sx, sy, clip)
                }
            }
        }

        let handRight = game.mainLoopCounter & 0x08 != 0
        let hatchDone: UInt8 = isR3 ? 96 : 128
        for (mx, my, wait) in game.activeMonsters() {
            let sx = VIEW_X0 + Int(Int8(bitPattern: mx &- vxU8)) * TILE_PX
            let sy = Int(Int8(bitPattern: my &- vyU8)) * TILE_PX
            shadow?.blitClipped(&fb, sx, sy, clip)
            let sp = wait < 64 ? eggCracked : wait < hatchDone ? monsterStand : handRight ? monsterRight : monsterLeft
            sp.blitClipped(&fb, sx, sy, clip)
        }
        if isR3 {
            for (spx, spy, frame) in game.activeSpirits() {
                let sx = VIEW_X0 + Int(Int8(bitPattern: spx &- vxU8)) * TILE_PX
                let sy = Int(Int8(bitPattern: spy &- vyU8)) * TILE_PX
                shadow?.blitClipped(&fb, sx, sy, clip)
                (frame & 1 == 0 ? r3Spirit1 : r3Spirit2).blitClipped(&fb, sx, sy, clip)
            }
        }
        var hide = false
        if case let .dying(step, _) = game.mode, step >= 6 { hide = true }
        if !hide {
            shadow?.blitClipped(&fb, VIEW_X0 + 14 * TILE_PX, 14 * TILE_PX, clip)
            let repton = reptonPaces?.sprite(game) ?? reptonPoses[game.reptonPose & 15]
            repton.blitClipped(&fb, VIEW_X0 + 14 * TILE_PX, 14 * TILE_PX, clip)
        }
    }

    private func renderStatus(_ game: ReptonGame, _ fb: inout [UInt32]) {
        let s = HIRES_SCALE, hw = HIRES_W, hh = HIRES_GAME_H
        HiResDraw.fillBackdropGradient(&fb, [18, 28, 52], [10, 14, 26])
        let brick = objectSprite(0, 0x16)
        let leftClip = ClipRect(x0: 0, y0: 0, x1: 52 * s, y1: hh)
        let rightClip = ClipRect(x0: hw - 52 * s, y0: 0, x1: hw, y1: hh)
        for row in 0 ..< 8 {
            let y = row * OBJ_PX
            brick.blitClipped(&fb, -44 * s, y, leftClip)
            brick.blitClipped(&fb, hw - 52 * s, y, rightClip)
        }
        logoBanner.blitClipped(&fb, 96 * s, 14 * s, FULL_CLIP)
        reptonPoses[10].blitClipped(&fb, 108 * s, 280 * s, FULL_CLIP)
        objectSprite(0, 0x1E).blitClipped(&fb, 108 * s, 410 * s, FULL_CLIP)
        objectSprite(0, 0x1D).blitClipped(&fb, 756 * s, 280 * s, FULL_CLIP)
        monsterLeft.blitClipped(&fb, 756 * s, 410 * s, FULL_CLIP)

        let subtitle: String
        if game.isRepton3 {
            let p = game.packs[game.packIdx]
            subtitle = "Repton +  •  \(p.collection.fullName) — \(p.name)"
        } else {
            subtitle = "Repton +  •  Repton 1 (Superior Software)"
        }
        text(&fb, WIN_W / 2, 216, subtitle, TextStyle(size: 23, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))

        HiResDraw.fillRect(&fb, 232, 254, 496, 338, 0x0016_2036)
        HiResDraw.strokeRect(&fb, 232, 254, 496, 338, 0x0046_5A82)

        let rows: [(String, String, String)] = [
            ("Score", String(game.score), ""),
            ("Hi-score", String(game.hiScore), ""),
            ("Time", String(game.timeLeft), ""),
            ("Lives", String(max(game.lives + 1, 0)), ""),
            ("Diamonds", game.diamondsLeft >= 10 ? "Plenty!" : String(game.diamondsLeft), ""),
            ("Screen", String(UnicodeScalar(UInt8(truncatingIfNeeded: 65 + game.level))), "(M - Map)"),
            ("Sound", game.soundOn ? "On" : "Off", "(S / Q)"),
            ("Music", game.musicOn ? "On" : "Off", "(D / W)"),
            ("Password", game.currentPassword(game.level), ""),
        ]
        let labelSt = TextStyle(size: 21, bold: false, rgb: 0x008A_E898, align: .right, shadow: true)
        let valSt = TextStyle(size: 21, bold: true, rgb: 0x00FF_F4D0, align: .left, shadow: true)
        let hintSt = TextStyle(size: 16, bold: false, rgb: 0x0094_A6C8, align: .right, shadow: false)
        for (i, (label, val, hint)) in rows.enumerated() {
            let y = 266 + i * 35
            text(&fb, 420, y, "\(label) :", labelSt)
            text(&fb, 442, y, val, valSt)
            if !hint.isEmpty { text(&fb, 708, y + 2, hint, hintSt) }
        }
        let prompt4 = game.isNewGameUnstarted ? "Press P to enter password" : "Press R to restart game"
        let hints: [(String, UInt32)] = [
            ("Press ESCAPE to kill yourself", 0x00E8_8878), ("Press RETURN to get back here", 0x00C8_D6F0),
            ("Press SPACE to play game", 0x00FF_E458), (prompt4, 0x0094_E8A8),
        ]
        for (i, (t, col)) in hints.enumerated() {
            text(&fb, WIN_W / 2, 610 + i * 34, t, TextStyle(size: 21, bold: i == 2, rgb: col, align: .center, shadow: true))
        }
    }

    private func renderMinimap(_ game: ReptonGame, _ fb: inout [UInt32]) {
        let mm = 24 * HIRES_SCALE
        let clip = ClipRect(x0: VIEW_X0, y0: 0, x1: VIEW_X0 + PLAYFIELD_PX, y1: HIRES_GAME_H)
        HiResDraw.fillRect(&fb, 0, 0, WIN_W, GAME_H, 0x000E_111A)
        HiResDraw.fillRect(&fb, 96, 0, 768, GAME_H, 0x0010_1828)
        let map = game.map
        let isR3 = game.isRepton3
        for y in 0 ..< 32 {
            for x in 0 ..< 32 {
                let obj = map[y * 32 + x]
                if isR3 {
                    r3MinimapSprite(obj)?.blitClipped(&fb, VIEW_X0 + x * mm, y * mm, clip)
                } else if Int(obj) < 31 {
                    minimapObjects[Int(obj)].blitClipped(&fb, VIEW_X0 + x * mm, y * mm, clip)
                }
            }
        }
        let (rx, ry) = game.reptonMapPos()
        let blink = game.mainLoopCounter & 0x10 == 0
        let lx = 96 + rx * 24, ly = ry * 24
        HiResDraw.fillRect(&fb, lx, ly, 24, 24, blink ? 0x0024_3C5A : 0x0018_283E)
        minimapRepton.blitClipped(&fb, VIEW_X0 + rx * mm, ry * mm, clip)
        HiResDraw.strokeRect(&fb, max(lx - 2, 0), max(ly - 2, 0), 28, 28, blink ? 0x00FF_E848 : 0x0052_F0FF)
        if blink { HiResDraw.strokeRect(&fb, max(lx - 4, 0), max(ly - 4, 0), 32, 32, 0x00FF_FFFF) }
        let letter = String(UnicodeScalar(UInt8(truncatingIfNeeded: 65 + game.level)))
        text(&fb, 48, 340, "MAP \(letter)", TextStyle(size: 18, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))
        text(&fb, WIN_W - 48, 340, "SPACE", TextStyle(size: 16, bold: true, rgb: 0x00A8_C2E8, align: .center, shadow: true))
    }

    private func renderPassword(_ game: ReptonGame, _ fb: inout [UInt32]) {
        HiResDraw.fillBackdropGradient(&fb, [18, 28, 52], [10, 14, 26])
        text(&fb, WIN_W / 2, 18, "Games, Packs & Level Select",
             TextStyle(size: 25, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))

        let collections = game.availableCollections()
        let activeCol = game.browsingPack.collection
        if collections.count > 1 {
            let count = collections.count
            let tabW = (752 - 8 * (count - 1)) / count
            for (idx, col) in collections.enumerated() {
                let tx = 104 + idx * (tabW + 8)
                let active = col == activeCol
                let hovered = game.hoveredCollectionTab == col
                HiResDraw.fillRect(&fb, tx, 66, tabW, 32, active ? 0x002D_548A : hovered ? 0x001E_345A : 0x0013_1E34)
                HiResDraw.strokeRect(&fb, tx, 66, tabW, 32, active ? 0x00FF_E252 : hovered ? 0x0078_F0A0 : 0x003D_5075)
                text(&fb, tx + tabW / 2, 72, col.shortLabel,
                     TextStyle(size: 15.5, bold: active || hovered,
                               rgb: active ? 0x00FF_F4B8 : hovered ? 0x00FF_FFFF : 0x00A8_BCE0, align: .center, shadow: active))
            }
        }

        let sub = game.packsInCollection(activeCol)
        if sub.count > 1 {
            let count = min(sub.count, 6)
            let tabW = (752 - 8 * (count - 1)) / count
            for (i, pidx) in sub.prefix(count).enumerated() {
                let tx = 104 + i * (tabW + 8)
                let active = pidx == game.browsingPackIdx
                let hovered = game.hoveredPackTab == pidx
                HiResDraw.fillRect(&fb, tx, 106, tabW, 32, active ? 0x001F_6B44 : hovered ? 0x001E_345A : 0x0011_1A2E)
                HiResDraw.strokeRect(&fb, tx, 106, tabW, 32, active ? 0x0078_F0A0 : hovered ? 0x00A0_D0FF : 0x0036_486A)
                text(&fb, tx + tabW / 2, 112, game.packs[pidx].name,
                     TextStyle(size: 16, bold: active || hovered,
                               rgb: active ? 0x00FF_FFFF : hovered ? 0x00E8_F4FF : 0x0098_AECB, align: .center, shadow: active))
            }
        } else {
            HiResDraw.fillRect(&fb, 104, 106, 752, 32, 0x0013_223C)
            HiResDraw.strokeRect(&fb, 104, 106, 752, 32, 0x003D_527A)
            text(&fb, WIN_W / 2, 112, game.browsingPack.subtitle,
                 TextStyle(size: 16, bold: true, rgb: 0x00B8_D0F0, align: .center, shadow: false))
        }

        HiResDraw.fillRect(&fb, 104, 150, 752, 46, 0x0010_182A)
        HiResDraw.strokeRect(&fb, 104, 150, 752, 46, game.passwordError ? 0x00FF_6054 : 0x005A_7EB8)
        text(&fb, 124, 162, "Enter password:", TextStyle(size: 18, bold: false, rgb: 0x0094_A8CC, align: .left, shadow: false))
        text(&fb, 296, 160, game.textBuf + "_", TextStyle(size: 21, bold: true, rgb: 0x00FF_FFFF, align: .left, shadow: true))
        if game.passwordError {
            text(&fb, 840, 163, "Not recognised", TextStyle(size: 16, bold: true, rgb: 0x00FF_6858, align: .right, shadow: false))
        }

        HiResDraw.fillRect(&fb, 96, 208, 768, 496, 0x0016_2036)
        HiResDraw.strokeRect(&fb, 96, 208, 768, 496, 0x0046_5A82)
        let pack = game.browsingPack
        let pid = pack.id
        let n = pack.numLevels
        text(&fb, 124, 220, "\(pack.name) — \(pack.subtitle)",
             TextStyle(size: 16, bold: true, rgb: 0x00A8_BCE0, align: .left, shadow: false))
        let nextLvl = game.progress.firstUncompletedUnlockedIn(pid, n)
        for lvl in 0 ..< n {
            let rowY = 252 + lvl * 37
            let unlocked = game.progress.isUnlockedIn(pid, lvl, n)
            let completed = game.progress.isCompletedIn(pid, lvl, n)
            let hovered = game.hoveredPasswordRow == lvl
            let selected = lvl == game.selectedLevel
            if hovered && unlocked {
                HiResDraw.fillRect(&fb, 108, rowY, 744, 32, 0x002B_4474)
                HiResDraw.strokeRect(&fb, 108, rowY, 744, 32, 0x0078_F0A0)
            } else if selected && unlocked {
                HiResDraw.fillRect(&fb, 108, rowY, 744, 32, 0x0020_3254)
                HiResDraw.strokeRect(&fb, 108, rowY, 744, 32, 0x00FF_E252)
            }
            let letter = String(UnicodeScalar(UInt8(truncatingIfNeeded: 65 + lvl)))
            let screenCol: UInt32 = hovered || selected ? 0x00FF_E858 : unlocked ? 0x00F0_F4FF : 0x0064_7492
            text(&fb, 128, rowY + 4, "Screen \(letter)",
                 TextStyle(size: 18, bold: hovered || selected || unlocked, rgb: screenCol, align: .left, shadow: hovered || selected))
            let (badge, badgeCol): (String, UInt32) = completed ? ("DONE", 0x0078_E890)
                : unlocked && lvl == nextLvl ? ("NEXT", 0x00FF_D848)
                : unlocked ? ("OPEN", 0x006E_D8FF) : ("LOCKED", 0x0058_6682)
            text(&fb, 318, rowY + 4, badge, TextStyle(size: 16, bold: true, rgb: badgeCol, align: .center, shadow: false))
            let (pwText, pwCol): (String, UInt32) = unlocked
                ? (game.passwordForPack(game.browsingPackIdx, lvl), hovered || selected ? 0x00FF_FFFF : 0x00D8_E4F8)
                : ("••••••••", 0x004E_5C76)
            text(&fb, 404, rowY + 4, pwText,
                 TextStyle(size: 18, bold: hovered || selected, rgb: pwCol, align: .left, shadow: hovered || selected))
            if unlocked {
                HiResDraw.fillRect(&fb, 768, rowY + 3, 72, 26, hovered ? 0x002E_B85C : selected ? 0x0024_8C4A : 0x001D_683A)
                HiResDraw.strokeRect(&fb, 768, rowY + 3, 72, 26, hovered ? 0x00FF_FFFF : 0x0068_E890)
                HiResDraw.drawPlayTriangle(&fb, 797, rowY + 8, 15, 16, 0x00FF_FFFF)
            }
        }
        text(&fb, WIN_W / 2, 718, "Click a Pack tab or use Left/Right arrows  •  ESC or F4 to go back",
             TextStyle(size: 16, bold: true, rgb: 0x00B8_C8E4, align: .center, shadow: true))
    }

    private func renderHighScoreEntry(_ game: ReptonGame, _ fb: inout [UInt32]) {
        let s = HIRES_SCALE
        HiResDraw.fillBackdropGradient(&fb, [18, 28, 52], [10, 14, 26])
        logoBanner.blitClipped(&fb, 96 * s, 36 * s, FULL_CLIP)
        text(&fb, WIN_W / 2, 300, "Congratulations! Enter your name:",
             TextStyle(size: 28, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))
        HiResDraw.fillRect(&fb, 220, 370, 520, 64, 0x0010_182A)
        HiResDraw.strokeRect(&fb, 220, 370, 520, 64, 0x0082_E898)
        text(&fb, WIN_W / 2, 384, game.textBuf + "_", TextStyle(size: 28, bold: true, rgb: 0x00FF_FFFF, align: .center, shadow: true))
    }

    private func renderHighScoreTable(_ game: ReptonGame, _ fb: inout [UInt32]) {
        let s = HIRES_SCALE
        HiResDraw.fillBackdropGradient(&fb, [18, 28, 52], [10, 14, 26])
        logoBanner.blitClipped(&fb, 96 * s, 16 * s, FULL_CLIP)
        text(&fb, WIN_W / 2, 218, "By Superior Software — High Scores",
             TextStyle(size: 22, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))
        HiResDraw.fillRect(&fb, 180, 260, 600, 368, 0x0016_2036)
        HiResDraw.strokeRect(&fb, 180, 260, 600, 368, 0x0046_5A82)
        let rankSt = TextStyle(size: 22, bold: true, rgb: 0x00FF_E252, align: .left, shadow: true)
        let scoreSt = TextStyle(size: 22, bold: true, rgb: 0x008A_E898, align: .right, shadow: true)
        let nameSt = TextStyle(size: 22, bold: false, rgb: 0x00F0_F4FF, align: .left, shadow: true)
        for (i, (sc, name)) in game.highScoresList().prefix(8).enumerated() {
            let y = 276 + i * 42
            text(&fb, 212, y, "\(i + 1).", rankSt)
            text(&fb, 350, y, String(sc), scoreSt)
            text(&fb, 384, y, name, nameSt)
        }
        text(&fb, WIN_W / 2, 646, "Last Score : \(game.score)",
             TextStyle(size: 22, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))
        text(&fb, WIN_W / 2, 694, "Press SPACE BAR to play",
             TextStyle(size: 24, bold: true, rgb: 0x00FF_FFFF, align: .center, shadow: true))
    }

    private func renderCompleted(_ game: ReptonGame, _ fb: inout [UInt32]) {
        let s = HIRES_SCALE
        HiResDraw.fillBackdropGradient(&fb, [20, 32, 62], [10, 14, 28])
        finishedBanner.blitClipped(&fb, 96 * s, 80 * s, FULL_CLIP)
        reptonPoses[10].blitClipped(&fb, 432 * s, 290 * s, FULL_CLIP)
        objectSprite(0, 0x1E).blitClipped(&fb, 280 * s, 290 * s, FULL_CLIP)
        objectSprite(0, 0x1E).blitClipped(&fb, 584 * s, 290 * s, FULL_CLIP)
        let msg = game.startedOnLevel == 0 ? "Amazing! Now try again."
            : "Well done. Now do that from the very start of screen one."
        text(&fb, WIN_W / 2, 450, msg, TextStyle(size: 26, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))
        text(&fb, WIN_W / 2, 620, "Press SPACE to continue",
             TextStyle(size: 24, bold: true, rgb: 0x00FF_FFFF, align: .center, shadow: true))
    }

    private func drawOverlayBanner(_ fb: inout [UInt32], _ t: String, _ color: UInt32) {
        HiResDraw.fillRect(&fb, 280, 332, 400, 96, 0x0014_1828)
        HiResDraw.strokeRect(&fb, 280, 332, 400, 96, color)
        text(&fb, WIN_W / 2, 358, t, TextStyle(size: 34, bold: true, rgb: color, align: .center, shadow: true))
    }
}
