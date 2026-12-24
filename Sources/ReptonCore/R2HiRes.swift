// Repton Two's Hi-Res picture (1920 x 1664), as v1.0 drew it (src/bin/repton2/hires.rs): the
// shared 128 x 128 object sprites scaled to 192 x 192 by nearest pixel, the jigsaw pieces drawn
// from repton2.bin on gold tiles, the meteors, the world status screen and the map.

import Foundation

private let R2_VIEW_X0 = 96 * HIRES_SCALE
private let R2_PLAYFIELD_PX = 768 * HIRES_SCALE
private let R2_OBJ_PX = 96 * HIRES_SCALE
private let R2_TILE_PX = 24 * HIRES_SCALE
private let R2_FULL_CLIP = ClipRect(x0: 0, y0: 0, x1: HIRES_W, y1: HIRES_GAME_H)

/// v1.0's Sprite::from_png_scaled: nearest-pixel resize.
private func r2Sprite(_ relPath: String, _ dw: Int, _ dh: Int) -> Sprite {
    let src = RgbaImage.load(relPath)
    let sx = Double(src.w) / Double(max(dw, 1))
    let sy = Double(src.h) / Double(max(dh, 1))
    var px = [UInt8](repeating: 0, count: dw * dh * 4)
    for y in 0 ..< dh {
        let y0 = min(Int(Double(y) * sy), src.h - 1)
        for x in 0 ..< dw {
            let x0 = min(Int(Double(x) * sx), src.w - 1)
            let s = (y0 * src.w + x0) * 4, d = (y * dw + x) * 4
            px[d] = src.px[s]
            px[d + 1] = src.px[s + 1]
            px[d + 2] = src.px[s + 2]
            px[d + 3] = src.px[s + 3]
        }
    }
    return Sprite(RgbaImage(w: dw, h: dh, px: px))
}

@inline(__always) private func floorDiv4(_ a: Int) -> Int { a >= 0 ? a / 4 : -((-a + 3) / 4) }

public final class R2HiResRenderer {
    public let pixarDiorama: Bool
    private let earth1, earth2, earth3, diamond, key, skull, transporter, cage, safe, rock, egg: Sprite
    private let wall, wallSolid, wallYellow, crown, timeCapsule: Sprite
    private let reptonStand, reptonLeft, reptonRight, reptonClimb, explosion, eggCracked: Sprite
    private let reptonWalkLeft: [Sprite]
    private let reptonWalkRight: [Sprite]
    private let reptonClimbFrames: [Sprite]
    private let monsterL, monsterR, spirit1, spirit2: Sprite
    private let mmEarth1, mmEarth2, mmEarth3, mmDiamond, mmKey, mmSkull, mmTransporter, mmCage: Sprite
    private let mmSafe, mmRock, mmEgg, mmWall, mmWallSolid, mmWallYellow, mmCrown, mmTimeCapsule: Sprite
    private let mmRepton, logo: Sprite
    private let cavernBackdrop: Sprite?
    private let contactShadow: Sprite?
    private let meteorSprite: Sprite?
    private let font = MacFontRenderer()

    public init(pixarDiorama: Bool = false) {
        self.pixarDiorama = pixarDiorama
        func load(_ n: String) -> Sprite {
            if pixarDiorama {
                return Sprite(RgbaImage.load("sprites/\(n).png", preferPixar: true).scaled(R2_OBJ_PX, R2_OBJ_PX))
            }
            return r2Sprite("sprites/\(n).png", R2_OBJ_PX, R2_OBJ_PX)
        }
        func mm(_ n: String) -> Sprite {
            if pixarDiorama {
                return Sprite(RgbaImage.load("sprites/\(n).png", preferPixar: true).scaled(24 * HIRES_SCALE, 24 * HIRES_SCALE))
            }
            return r2Sprite("sprites/\(n).png", 24 * HIRES_SCALE, 24 * HIRES_SCALE)
        }
        earth1 = load("earth_1"); earth2 = load("earth_2"); earth3 = load("earth_mesh")
        diamond = load("diamond"); key = load("key"); skull = load("r3_skull")
        transporter = load("r3_transporter"); cage = load("r3_cage"); safe = load("safe")
        rock = load("rock"); egg = load("egg"); wall = load("wall_brick_center")
        wallSolid = load("wall_solid_center"); wallYellow = load("wall_yellow_bricks")
        crown = load("r3_crown"); timeCapsule = load("r3_time_capsule"); reptonStand = load("repton_stand")
        reptonLeft = load("repton_walk_left_1"); reptonRight = load("repton_walk_right_1")
        reptonClimb = load("repton_climb_left"); explosion = load("explosion_big")
        if pixarDiorama {
            reptonWalkLeft = [reptonLeft, load("repton_walk_left_2"), load("repton_walk_left_3"), load("repton_walk_left_4")]
            reptonWalkRight = [reptonRight, load("repton_walk_right_2"), load("repton_walk_right_3"), load("repton_walk_right_4")]
            reptonClimbFrames = [reptonClimb, load("repton_climb_right")]
            cavernBackdrop = HiResDraw.makeCavernBackdrop(size: R2_OBJ_PX)
            contactShadow = HiResDraw.makeContactShadow(size: R2_OBJ_PX)
            meteorSprite = HiResDraw.makeMeteorSprite(size: 64)
        } else {
            reptonWalkLeft = [reptonLeft]
            reptonWalkRight = [reptonRight]
            reptonClimbFrames = [reptonClimb]
            cavernBackdrop = nil
            contactShadow = nil
            meteorSprite = nil
        }
        eggCracked = load("egg_cracked"); monsterL = load("monster_left_hand")
        monsterR = load("monster_right_hand"); spirit1 = load("r3_spirit_1"); spirit2 = load("r3_spirit_2")
        mmEarth1 = mm("earth_1"); mmEarth2 = mm("earth_2"); mmEarth3 = mm("earth_mesh")
        mmDiamond = mm("diamond"); mmKey = mm("key"); mmSkull = mm("r3_skull")
        mmTransporter = mm("r3_transporter"); mmCage = mm("r3_cage"); mmSafe = mm("safe")
        mmRock = mm("rock"); mmEgg = mm("egg"); mmWall = mm("wall_brick_center")
        mmWallSolid = mm("wall_solid_center"); mmWallYellow = mm("wall_yellow_bricks")
        mmCrown = mm("r3_crown"); mmTimeCapsule = mm("r3_time_capsule"); mmRepton = mm("repton_stand")
        logo = pixarDiorama
            ? Sprite(RgbaImage.load("screens/repton2_title.png").scaled(768 * HIRES_SCALE, 192 * HIRES_SCALE))
            : r2Sprite("screens/repton2_logo.png", 768 * HIRES_SCALE, 192 * HIRES_SCALE)
    }

    public func render(_ game: Repton2Game, _ fb: inout [UInt32]) {
        switch game.mode {
        case .status: renderStatus(game, &fb)
        case .playing, .dying: renderPlayfield(game, &fb)
        case let .miniMap(peek): renderMinimap(game, peek, &fb)
        case .completed: renderCompleted(game, &fb)
        }
    }

    private func text2x(_ fb: inout [UInt32], _ x: Int, _ y: Int, _ text: String, _ style: TextStyle) {
        var st = style
        st.size *= Float(HIRES_SCALE)
        font.drawText(&fb, HIRES_W, HIRES_GAME_H, x * HIRES_SCALE, y * HIRES_SCALE, text, st)
    }

    private func objectSprite(_ obj: UInt8) -> Sprite {
        switch obj {
        case R2Obj.earth1: return earth1
        case R2Obj.earth2: return earth2
        case R2Obj.earth3: return earth3
        case R2Obj.diamond: return diamond
        case R2Obj.key: return key
        case R2Obj.skull: return skull
        case R2Obj.spiritOrFinish: return crown
        case R2Obj.statusTrigger: return timeCapsule
        case R2Obj.transporter: return transporter
        case R2Obj.cage: return cage
        case R2Obj.safe: return safe
        case R2Obj.rock: return rock
        case R2Obj.egg: return egg
        case 16 ... 21: return wall
        case 22 ... 25: return wallSolid
        default: return wallYellow
        }
    }

    private func minimapSprite(_ obj: UInt8) -> Sprite {
        switch obj {
        case R2Obj.earth1: return mmEarth1
        case R2Obj.earth2: return mmEarth2
        case R2Obj.earth3: return mmEarth3
        case R2Obj.diamond: return mmDiamond
        case R2Obj.key: return mmKey
        case R2Obj.skull: return mmSkull
        case R2Obj.spiritOrFinish: return mmCrown
        case R2Obj.statusTrigger: return mmTimeCapsule
        case R2Obj.transporter: return mmTransporter
        case R2Obj.cage: return mmCage
        case R2Obj.safe: return mmSafe
        case R2Obj.rock: return mmRock
        case R2Obj.egg: return mmEgg
        case 16 ... 21: return mmWall
        case 22 ... 25: return mmWallSolid
        default: return mmWallYellow
        }
    }

    /// A jigsaw piece from repton2.bin: carved brushed-gold beveled relief in Pixar diorama mode,
    /// classic gold tile in legacy Hi-Res mode.
    private func drawPuzzlePiece(_ fb: inout [UInt32], _ obj: UInt8, _ sx: Int, _ sy: Int, _ clip: ClipRect) {
        let pal: [UInt32] = pixarDiorama
            ? [0x0013_1C32, 0x00F6_C44A, 0x0064_E4FF, 0x008A_F09C]
            : [0x0018_2238, 0x00FF_D848, 0x0058_E8FF, 0x0078_F098]
        if pixarDiorama {
            let rx0 = max(sx, clip.x0), ry0 = max(sy, clip.y0)
            let rx1 = min(sx + R2_OBJ_PX, clip.x1), ry1 = min(sy + R2_OBJ_PX, clip.y1)
            if rx0 < rx1 && ry0 < ry1 {
                // Brushed antique-gold outer frame with recessed bevel
                for y in ry0 ..< ry1 {
                    let ly = y - sy
                    let row = y * HIRES_W
                    let frame = ly < 10 || ly >= R2_OBJ_PX - 10
                    let topHi = ly < 4
                    let botSh = ly >= R2_OBJ_PX - 4
                    for x in rx0 ..< rx1 {
                        let lx = x - sx
                        let isFrame = frame || lx < 10 || lx >= R2_OBJ_PX - 10
                        if isFrame {
                            let isTop = topHi || lx < 4
                            let isBot = botSh || lx >= R2_OBJ_PX - 4
                            fb[row + x] = isTop ? 0x00FF_E68E : (isBot ? 0x008C_5E18 : 0x00CE_962E)
                        }
                    }
                }
            }
        }
        let cell = R2_OBJ_PX / 4
        for py in 0 ..< 4 {
            for px in 0 ..< 4 {
                let bytes = r2LookupSubtileBytes(obj, px, py)
                let cx0 = sx + px * cell, cy0 = sy + py * cell
                for (scan, b) in bytes.enumerated() {
                    let y0 = cy0 + scan * 6
                    let cols = [
                        pal[Int(((b >> 6) & 2) | ((b >> 3) & 1))],
                        pal[Int(((b >> 5) & 2) | ((b >> 2) & 1))],
                        pal[Int(((b >> 4) & 2) | ((b >> 1) & 1))],
                        pal[Int(((b >> 3) & 2) | (b & 1))],
                    ]
                    for dy in 0 ..< 6 {
                        let y = y0 + dy
                        if y < clip.y0 || y >= clip.y1 { continue }
                        let row = y * HIRES_W
                        for (k, c) in cols.enumerated() {
                            let x0 = max(cx0 + k * 12, clip.x0), x1 = min(cx0 + (k + 1) * 12, clip.x1)
                            if x0 < x1 {
                                let ly = y - sy
                                for x in x0 ..< x1 {
                                    let lx = x - sx
                                    if pixarDiorama && (lx < 8 || lx >= R2_OBJ_PX - 8 || ly < 8 || ly >= R2_OBJ_PX - 8) {
                                        continue
                                    }
                                    fb[row + x] = c
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    private func renderPlayfield(_ game: Repton2Game, _ fb: inout [UInt32]) {
        let margin = R2_VIEW_X0
        fb.withUnsafeMutableBufferPointer { f in
            for y in 0 ..< HIRES_GAME_H {
                let r = y * HIRES_W
                for x in 0 ..< margin { f[r + x] = 0x000E_111A }
                for x in margin + R2_PLAYFIELD_PX ..< HIRES_W { f[r + x] = 0x000E_111A }
            }
        }
        HiResDraw.fillRect(&fb, 96, 0, 768, GAME_H, 0x0014_1B2D)

        let vx = Int(Int8(bitPattern: game.viewX)), vy = Int(Int8(bitPattern: game.viewY))
        let clip = ClipRect(x0: R2_VIEW_X0, y0: 0, x1: R2_VIEW_X0 + R2_PLAYFIELD_PX, y1: HIRES_GAME_H)
        if pixarDiorama, let bg = cavernBackdrop {
            HiResDraw.fillCavernBackdrop(&fb, bg, offX: vx * R2_TILE_PX, offY: vy * R2_TILE_PX, clip)
        }
        let tiles = game.screens[game.currentScreen].tiles
        func tileAt(_ ox: Int, _ oy: Int) -> UInt8 {
            ox >= 0 && ox < 32 && oy >= 0 && oy < 32 ? tiles[oy * 32 + ox] : R2Obj.wallFirst
        }
        func isWall(_ obj: UInt8) -> Bool {
            obj >= 16 && obj <= 31
        }
        func needsShadow(_ obj: UInt8) -> Bool {
            obj == R2Obj.rock || obj == R2Obj.diamond || obj == R2Obj.egg || obj == R2Obj.key
                || obj == R2Obj.skull || obj == R2Obj.spiritOrFinish || obj == R2Obj.statusTrigger
        }
        let shadow = pixarDiorama ? contactShadow : nil
        let oxMin = floorDiv4(vx) - 1, oxMax = floorDiv4(vx + 31) + 1
        let oyMin = floorDiv4(vy) - 1, oyMax = floorDiv4(vy + 31) + 1
        for oy in oyMin ... oyMax {
            for ox in oxMin ... oxMax {
                let obj = tileAt(ox, oy)
                let sx = R2_VIEW_X0 + (ox * 4 - vx) * R2_TILE_PX
                let sy = (oy * 4 - vy) * R2_TILE_PX
                if let sh = shadow, !isWall(obj) {
                    if isWall(tileAt(ox, oy - 1)) {
                        HiResDraw.applyEdgeAO(&fb, sx, sy, R2_OBJ_PX, 26, horizontal: false, clip)
                    }
                    if isWall(tileAt(ox - 1, oy)) {
                        HiResDraw.applyEdgeAO(&fb, sx, sy, 26, R2_OBJ_PX, horizontal: true, clip)
                    }
                    if !R2Obj.isEmpty(obj) && needsShadow(obj) {
                        sh.blitClipped(&fb, sx, sy, clip)
                    }
                }
                if R2Obj.isEmpty(obj) { continue }
                if R2Obj.isPuzzle(obj) {
                    drawPuzzlePiece(&fb, obj, sx, sy, clip)
                    continue
                }
                objectSprite(obj).blitClipped(&fb, sx, sy, clip)
            }
        }

        let handR = game.mainLoopCounter & 0x08 != 0
        for (mx, my, wait) in game.activeMonsters() {
            let sx = R2_VIEW_X0 + Int(Int8(bitPattern: mx &- game.viewX)) * R2_TILE_PX
            let sy = Int(Int8(bitPattern: my &- game.viewY)) * R2_TILE_PX
            shadow?.blitClipped(&fb, sx, sy, clip)
            let sp = wait < 64 ? eggCracked : (handR ? monsterR : monsterL)
            sp.blitClipped(&fb, sx, sy, clip)
        }
        for (spx, spy, frame) in game.activeSpirits() {
            let sx = R2_VIEW_X0 + Int(Int8(bitPattern: spx &- game.viewX)) * R2_TILE_PX
            let sy = Int(Int8(bitPattern: spy &- game.viewY)) * R2_TILE_PX
            shadow?.blitClipped(&fb, sx, sy, clip)
            (frame & 1 == 0 ? spirit1 : spirit2).blitClipped(&fb, sx, sy, clip)
        }
        for (mx, my) in game.activeMeteors() {
            let sx = R2_VIEW_X0 + Int(Int8(bitPattern: mx &- game.viewX)) * R2_TILE_PX + 24
            let sy = Int(Int8(bitPattern: my &- game.viewY)) * R2_TILE_PX + 24
            if let orb = meteorSprite {
                orb.blitClipped(&fb, sx - 8, sy - 8, clip)
            } else {
                let lx = min(max(sx / HIRES_SCALE, 0), WIN_W - 32)
                let ly = min(max(sy / HIRES_SCALE, 0), GAME_H - 32)
                if sx >= clip.x0 && sx < clip.x1 - 48 && sy >= clip.y0 && sy < clip.y1 - 48 {
                    HiResDraw.fillRect(&fb, lx, ly, 24, 24, 0x00FF_6820)
                    HiResDraw.fillRect(&fb, lx + 4, ly + 4, 16, 16, 0x00FF_E858)
                }
            }
        }

        let rSp: Sprite
        if case .dying = game.mode {
            rSp = explosion
        } else if game.vertDir != 0 {
            let idx = (Int(game.mainLoopCounter) / 5) & (reptonClimbFrames.count - 1)
            rSp = reptonClimbFrames[idx]
        } else if game.horizDir < 0 {
            let idx = (Int(game.mainLoopCounter) / 4) & (reptonWalkLeft.count - 1)
            rSp = reptonWalkLeft[idx]
        } else if game.horizDir > 0 {
            let idx = (Int(game.mainLoopCounter) / 4) & (reptonWalkRight.count - 1)
            rSp = reptonWalkRight[idx]
        } else {
            rSp = reptonStand
        }
        shadow?.blitClipped(&fb, R2_VIEW_X0 + 14 * R2_TILE_PX, 14 * R2_TILE_PX, clip)
        rSp.blitClipped(&fb, R2_VIEW_X0 + 14 * R2_TILE_PX, 14 * R2_TILE_PX, clip)

        text2x(&fb, 48, 40, "SCR \(game.currentScreenLetter)",
               TextStyle(size: 18, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))
    }

    private func renderStatus(_ game: Repton2Game, _ fb: inout [UInt32]) {
        let s = HIRES_SCALE, hw = HIRES_W, hh = HIRES_GAME_H
        HiResDraw.fillBackdropGradient(&fb, [16, 24, 48], [10, 14, 28])
        let leftClip = ClipRect(x0: 0, y0: 0, x1: 52 * s, y1: hh)
        let rightClip = ClipRect(x0: hw - 52 * s, y0: 0, x1: hw, y1: hh)
        for row in 0 ..< 8 {
            let y = row * R2_OBJ_PX
            wall.blitClipped(&fb, -44 * s, y, leftClip)
            wall.blitClipped(&fb, hw - 52 * s, y, rightClip)
        }
        logo.blitClipped(&fb, 96 * s, 14 * s, R2_FULL_CLIP)
        reptonStand.blitClipped(&fb, 108 * s, 280 * s, R2_FULL_CLIP)
        diamond.blitClipped(&fb, 108 * s, 410 * s, R2_FULL_CLIP)
        spirit1.blitClipped(&fb, 756 * s, 280 * s, R2_FULL_CLIP)
        monsterL.blitClipped(&fb, 756 * s, 410 * s, R2_FULL_CLIP)

        text2x(&fb, WIN_W / 2, 216, "Repton 2  •  16-Screen World Quest",
               TextStyle(size: 23, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))

        HiResDraw.fillRect(&fb, 232, 254, 496, 338, 0x0016_2036)
        HiResDraw.strokeRect(&fb, 232, 254, 496, 338, 0x0046_5A82)

        let c = game.counters
        let visited = game.screens.filter { $0.visited }.count
        let rows: [(String, String, String, Bool)] = [
            ("Score", "\(game.score)", "", false),
            ("Lives", "\(max(game.lives &+ 1, 0))", "", false),
            ("Screen", "\(game.currentScreenLetter) (\(visited)/16)", "(M - Map)", false),
            ("Diamonds", "\(c.diamonds)", c.diamonds == 0 ? "OPEN" : "", c.diamonds == 0),
            ("Earth", "\(c.earth)", c.earth == 0 ? "OPEN" : "", c.earth == 0),
            ("Monsters", "\(c.monsters)", c.monsters == 0 ? "OPEN" : "", c.monsters == 0),
            ("Puzzles", "\(c.puzzlePieces) / 42", c.puzzlePieces <= 1 ? "OPEN" : "", c.puzzlePieces <= 1),
            ("Transporters", "\(c.transporters) / 64", c.transporters == 0 ? "OPEN" : "", c.transporters == 0),
            ("Sound / Music", "\(game.soundOn ? "On" : "Off") / \(game.musicOn ? "On" : "Off")", "(F5 / F6)", false),
        ]
        let labelSt = TextStyle(size: 20, bold: false, rgb: 0x008A_E898, align: .right, shadow: true)
        let hintSt = TextStyle(size: 16, bold: false, rgb: 0x0094_A6C8, align: .right, shadow: false)
        for (i, (label, val, hint, done)) in rows.enumerated() {
            let y = 266 + i * 35
            text2x(&fb, 424, y, "\(label) :", labelSt)
            text2x(&fb, 444, y, val,
                   TextStyle(size: 20, bold: true, rgb: done ? 0x0078_F098 : 0x00FF_F4D0, align: .left, shadow: true))
            if !hint.isEmpty {
                var h = hintSt
                if done {
                    h.rgb = 0x0078_F098
                    h.bold = true
                }
                text2x(&fb, 708, y + 2, hint, h)
            }
        }

        let prompt4 = game.saveFlash > 0 ? "World progress saved to disk!" : "Press F4 to save world  (R to restart)"
        let hints: [(String, UInt32)] = [
            ("Press ESCAPE to kill yourself", 0x00E8_8878),
            ("Press RETURN to get back here", 0x00C8_D6F0),
            ("Press SPACE to play game", 0x00FF_E458),
            (prompt4, 0x0094_E8A8),
        ]
        for (i, (text, col)) in hints.enumerated() {
            text2x(&fb, WIN_W / 2, 610 + i * 34, text,
                   TextStyle(size: 21, bold: i == 2, rgb: col, align: .center, shadow: true))
        }
    }

    private func renderMinimap(_ game: Repton2Game, _ peek: Int, _ fb: inout [UInt32]) {
        let mmTile = 24 * HIRES_SCALE
        let clip = ClipRect(x0: R2_VIEW_X0, y0: 0, x1: R2_VIEW_X0 + R2_PLAYFIELD_PX, y1: HIRES_GAME_H)
        HiResDraw.fillRect(&fb, 0, 0, WIN_W, GAME_H, 0x000E_111A)
        HiResDraw.fillRect(&fb, 96, 0, 768, GAME_H, 0x0010_1828)

        let tiles = game.screens[peek].tiles
        if peek == 0 {
            let px0 = 96 + 12 * 24, py0 = 24 * 24, pw = 12 * 24, ph = 7 * 24
            HiResDraw.fillRect(&fb, px0, py0, pw, ph, 0x0015_2036)
            HiResDraw.strokeRect(&fb, px0 - 2, py0 - 2, pw + 4, ph + 4, 0x0060_78A8)
            let collected = game.counters.puzzlePieces >= 42 ? 0 : 42 - game.counters.puzzlePieces
            if collected == 0 {
                text2x(&fb, px0 + pw / 2, py0 + ph / 2 - 14, "PUZZLE AREA (0 / 42)",
                       TextStyle(size: 16, bold: true, rgb: 0x007A_94C4, align: .center, shadow: false))
            }
        }
        for y in 0 ..< 32 {
            for x in 0 ..< 32 {
                let obj = tiles[y * 32 + x]
                if R2Obj.isEmpty(obj) { continue }
                let dx = R2_VIEW_X0 + x * mmTile, dy = y * mmTile
                if R2Obj.isPuzzle(obj) {
                    let lx = 96 + x * 24, ly = y * 24
                    HiResDraw.fillRect(&fb, lx + 1, ly + 1, 22, 22, 0x0026_3858)
                    HiResDraw.strokeRect(&fb, lx + 1, ly + 1, 22, 22, 0x00FF_D848)
                    HiResDraw.fillRect(&fb, lx + 6, ly + 6, 12, 12, 0x00FF_C030)
                    continue
                }
                minimapSprite(obj).blitClipped(&fb, dx, dy, clip)
            }
        }

        if peek == game.currentScreen {
            let (rx, ry) = game.reptonMapPos()
            let blink = game.mainLoopCounter & 0x10 == 0
            let mx = R2_VIEW_X0 + rx * mmTile, my = ry * mmTile
            let lx = 96 + rx * 24, ly = ry * 24
            HiResDraw.fillRect(&fb, lx, ly, 24, 24, blink ? 0x0024_3C5A : 0x0018_283E)
            mmRepton.blitClipped(&fb, mx, my, clip)
            HiResDraw.strokeRect(&fb, max(lx - 2, 0), max(ly - 2, 0), 28, 28, blink ? 0x00FF_E848 : 0x0052_F0FF)
            if blink { HiResDraw.strokeRect(&fb, max(lx - 4, 0), max(ly - 4, 0), 32, 32, 0x00FF_FFFF) }
        }

        let letter = Character(UnicodeScalar(UInt8(65) &+ UInt8(truncatingIfNeeded: peek)))
        text2x(&fb, 48, 320, "MAP \(letter)",
               TextStyle(size: 18, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))
        text2x(&fb, 48, 354, "32x32",
               TextStyle(size: 13, bold: false, rgb: 0x007E_94BC, align: .center, shadow: false))
        text2x(&fb, WIN_W - 48, 320, "L / R",
               TextStyle(size: 16, bold: true, rgb: 0x00A8_C2E8, align: .center, shadow: true))
        text2x(&fb, WIN_W - 48, 352, "SPACE",
               TextStyle(size: 13, bold: false, rgb: 0x007E_94BC, align: .center, shadow: false))
    }

    private func renderCompleted(_ game: Repton2Game, _ fb: inout [UInt32]) {
        HiResDraw.fillBackdropGradient(&fb, [16, 24, 48], [10, 14, 28])
        text2x(&fb, WIN_W / 2, 240, "REPTON 2 IS ENDED!",
               TextStyle(size: 42, bold: true, rgb: 0x00FF_E252, align: .center, shadow: true))
        text2x(&fb, WIN_W / 2, 340, "Final Score: \(game.score)",
               TextStyle(size: 28, bold: true, rgb: 0x0078_F098, align: .center, shadow: true))
        text2x(&fb, WIN_W / 2, 460, "Press SPACE to start a new 16-screen quest",
               TextStyle(size: 20, bold: false, rgb: 0x00C8_D6F0, align: .center, shadow: true))
    }
}
