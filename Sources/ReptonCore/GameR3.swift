// Repton 3 packs on the shared 32 x 32 map (the 28 x 24 screen at 1...28, 1...24 inside a wall
// border): the timebomb, spirits that follow the left-hand wall and turn cages into diamonds,
// fungus that grows, transporters, skulls, crowns, time capsules, rocks and eggs, hatched
// monsters, and each pack's own sprites and palette. From src/game_r3.rs (v1.0).

import Foundation

public enum SpiritDir: Equatable {
    case north, east, south, west

    var delta: (Int8, Int8) {
        switch self {
        case .north: return (0, -1)
        case .east: return (1, 0)
        case .south: return (0, 1)
        case .west: return (-1, 0)
        }
    }

    var left: SpiritDir {
        switch self {
        case .north: return .west
        case .east: return .north
        case .south: return .east
        case .west: return .south
        }
    }

    var right: SpiritDir {
        switch self {
        case .north: return .east
        case .east: return .south
        case .south: return .west
        case .west: return .north
        }
    }
}

struct Spirit {
    var active: Bool
    var xpos: UInt8
    var ypos: UInt8
    var dx: Int8
    var dy: Int8
    var dir: SpiritDir
    var frame: UInt8
}

struct R3Monster {
    var active = false
    var xpos: UInt8 = 0
    var ypos: UInt8 = 0
    var dx: Int8 = 0
    var dy: Int8 = 0
    var waitCounter: UInt8 = 0
}

struct R3State {
    var startX = 1
    var startY = 1
    var timeLimit: UInt32 = 5000
    var hasTimebomb = false
    var levelWon = false
    var crownsCollected: UInt32 = 0
    var totalCrowns: UInt32 = 0
    var transporters: [Transporter] = []
    var spirits: [Spirit] = []
    var monsters: [R3Monster] = []
    var fallingEgg = [Bool](repeating: false, count: 1024)
    var fungusTick: UInt16 = 0
    var fungusGrace: UInt16 = 120
}

/// Repton's pose (0-15) as a Repton 3 sprite (0-47).
public func r3ReptonSpriteId(_ pose: Int) -> Int {
    switch pose {
    case 0: return Int(R3Obj.REPTON_UP_1)
    case 1: return Int(R3Obj.REPTON_UP_2)
    case 2: return Int(R3Obj.REPTON_RIGHT_1)
    case 3: return Int(R3Obj.REPTON_RIGHT_2)
    case 4: return Int(R3Obj.REPTON_RIGHT_3)
    case 5: return Int(R3Obj.REPTON_RIGHT_4)
    case 6: return Int(R3Obj.REPTON_LEFT_1)
    case 7: return Int(R3Obj.REPTON_LEFT_2)
    case 8: return Int(R3Obj.REPTON_LEFT_3)
    case 9: return Int(R3Obj.REPTON_LEFT_4)
    case 11: return Int(R3Obj.REPTON_LOOK_RIGHT)
    case 12: return Int(R3Obj.REPTON_LOOK_LEFT)
    default: return Int(R3Obj.REPTON)
    }
}

extension ReptonGame {
    public var currentR3Pack: Repton3Pack? { packIdx < packs.count ? packs[packIdx].asRepton3 : nil }
    public var isRepton3: Bool { currentR3Pack != nil }

    public func activeSpirits() -> [(UInt8, UInt8, UInt8)] {
        r3.spirits.filter { $0.active }.map { ($0.xpos, $0.ypos, $0.frame) }
    }

    func loadR3Level(_ levelIn: Int) {
        guard let pack = currentR3Pack else { return }
        let idx = levelIn % pack.levels.count
        level = idx
        let lvl = pack.levels[idx]
        for i in 0 ..< 1024 { map[i] = R3Obj.WALL }
        r3 = R3State()
        r3.timeLimit = max(lvl.timeLimit, 200)
        r3.transporters = lvl.transporters.map {
            Transporter(srcX: $0.srcX + 1, srcY: $0.srcY + 1, dstX: $0.dstX + 1, dstY: $0.dstY + 1)
        }
        r3.fungusTick = 0
        r3.fungusGrace = 100
        diamondsLeft = 0
        var sx = 1, sy = 1
        for y in 0 ..< R3_MAP_H {
            for x in 0 ..< R3_MAP_W {
                var obj = lvl.tiles[y * R3_MAP_W + x]
                let mx = x + 1, my = y + 1
                switch obj {
                case R3Obj.REPTON:
                    sx = mx
                    sy = my
                    obj = R3Obj.EMPTY
                case R3Obj.SPIRIT:
                    obj = R3Obj.EMPTY
                    r3.spirits.append(Spirit(active: true, xpos: UInt8(truncatingIfNeeded: mx * 4),
                                             ypos: UInt8(truncatingIfNeeded: my * 4), dx: 0, dy: 0, dir: .north, frame: 0))
                case R3Obj.DIAMOND, R3Obj.SAFE, R3Obj.CAGE: diamondsLeft += 1
                case R3Obj.TIMEBOMB: r3.hasTimebomb = true
                case R3Obj.CROWN: r3.totalCrowns += 1
                default: break
                }
                map[my * 32 + mx] = obj
            }
        }
        r3.startX = sx
        r3.startY = sy
        for i in r3.spirits.indices {
            r3.spirits[i].dir = r3SpiritInitialDir(Int(r3.spirits[i].xpos >> 2), Int(r3.spirits[i].ypos >> 2))
        }
        monsters = [Monster](repeating: Monster(), count: 4)
    }

    func resetR3LifeState() {
        reptonPose = 10
        mainLoopCounter = 0
        idleCounter = 0
        timeLeft = r3.timeLimit
        viewX = UInt8(truncatingIfNeeded: r3.startX * 4) &- 14
        viewY = UInt8(truncatingIfNeeded: r3.startY * 4) &- 14
        vertDir = 0
        horizDir = 0
        musicEnabled = false
    }

    func applyR3LevelPalette() {
        if let pack = currentR3Pack {
            screen.setR3Palette(pack.levels[level % pack.levels.count].palette)
        }
    }

    func drawR3ScreenCell(_ col: Int, _ row: Int, _ tx: UInt8, _ ty: UInt8) {
        guard let pack = currentR3Pack else { return }
        let obj: UInt8
        if tx >= 128 || ty >= 128 {
            obj = R3Obj.WALL
        } else {
            let raw = map[Int(ty >> 2) * 32 + Int(tx >> 2)]
            obj = raw >= 48 ? R3Obj.EMPTY : raw
        }
        screen.drawR3Cell(col, row, pack.sprites[Int(obj)], Int(tx & 3), Int(ty & 3))
    }

    func drawR3Repton() {
        if reptonPose >= 13 {
            screen.drawSprite4x4(14, 14, REPTON_POSE_OFFSETS[reptonPose & 15])
            return
        }
        guard let pack = currentR3Pack else { return }
        screen.drawR3Sprite4x4(14, 14, pack.sprites[r3ReptonSpriteId(reptonPose)])
    }

    private func drawR3WorldSprite(_ tx: UInt8, _ ty: UInt8, _ spriteId: Int) {
        guard let pack = currentR3Pack, spriteId < pack.sprites.count else { return }
        let (sx, sy) = worldToScreen(tx, ty)
        screen.drawR3Sprite4x4(sx, sy, pack.sprites[spriteId])
    }

    func drawR3WorldObjectTiles(_ ox: Int, _ oy: Int) {
        let tx0 = UInt8(truncatingIfNeeded: ox * 4), ty0 = UInt8(truncatingIfNeeded: oy * 4)
        for dy in 0 ..< UInt8(4) {
            for dx in 0 ..< UInt8(4) {
                let tx = tx0 &+ dx, ty = ty0 &+ dy
                let (sx, sy) = worldToScreen(tx, ty)
                if (0 ..< 32).contains(sx) && (0 ..< 32).contains(sy) { drawR3ScreenCell(sx, sy, tx, ty) }
            }
        }
    }

    private func redrawR3Viewport() {
        for row in 0 ..< 32 {
            let ty = viewY &+ UInt8(row)
            for col in 0 ..< 32 { drawR3ScreenCell(col, row, viewX &+ UInt8(col), ty) }
        }
        drawR3AllEntities()
        drawR3Repton()
    }

    func drawR3AllEntities() {
        let mSprite = mainLoopCounter & 0x08 != 0 ? Int(R3Obj.MONSTER2) : Int(R3Obj.MONSTER)
        for m in r3.monsters where m.active {
            drawR3WorldSprite(m.xpos, m.ypos, m.waitCounter < 64 ? Int(R3Obj.BROKEN_EGG) : mSprite)
        }
        for s in r3.spirits where s.active {
            drawR3WorldSprite(s.xpos, s.ypos, s.frame & 1 == 0 ? Int(R3Obj.SPIRIT) : Int(R3Obj.SPIRIT2))
        }
    }

    func renderR3Minimap() {
        screen.clear()
        screen.setMinimapPalette()
        for y in 0 ..< 32 {
            for x in 0 ..< 32 {
                let obj = map[y * 32 + x]
                let tile: UInt8
                switch obj {
                case R3Obj.EMPTY: tile = 0x73
                case R3Obj.GROUND1: tile = 0x24
                case R3Obj.GROUND2: tile = 0x25
                case R3Obj.DIAMOND: tile = 0xC3
                case R3Obj.SAFE: tile = 0xBD
                case R3Obj.KEY: tile = 0xBE
                case R3Obj.EGG: tile = 0xBF
                case R3Obj.ROCK: tile = 0xC0
                case R3Obj.TIMEBOMB: tile = 0x69
                case R3Obj.TRANSPORTER: tile = 0x66
                case R3Obj.CROWN: tile = 0x70
                case R3Obj.TIME_CAPSULE: tile = 0x72
                case R3Obj.CAGE: tile = 0x75
                case R3Obj.FUNGUS: tile = 0x76
                case R3Obj.SKULL: tile = 0x77
                default: tile = R3Obj.isWall(obj) ? 0x0C : 0x73
                }
                screen.drawTile(x, y, tile)
            }
        }
        let (rx, ry) = reptonMapPos()
        screen.drawMinimapMarker(rx, ry, true)
    }

    // MARK: - Gameplay step (about 25 Hz)

    func stepR3Gameplay(_ input: InputState, _ audio: SoundSink) {
        if (viewX &+ 2) & 3 == 0 && (viewY &+ 2) & 3 == 0 { r3CheckMovementInput(input) }

        if vertDir > 0 { r3MoveUp() } else if vertDir < 0 { r3MoveDown() }
        if horizDir < 0 { r3MoveLeft(audio) } else if horizDir > 0 { r3MoveRight(audio) }

        if vertDir != 0 { reptonPose = Int((viewY >> 2) & 1); lastVertDir = vertDir }
        if horizDir != 0 {
            let idx = Int((viewX >> 1) & 7)
            reptonPose = horizDir < 0 ? REPTON_MOVING_LEFT_SPRITES[idx] : REPTON_MOVING_RIGHT_SPRITES[idx]
        }
        if vertDir != 0 || horizDir != 0 {
            idleCounter = 0
        } else if idleCounter >= 128 {
            reptonPose = REPTON_STANDING_IDLE_SPRITES[Int((mainLoopCounter >> 4) & 3)]
            drawR3Repton()
        } else {
            idleCounter &+= 1
        }

        if r3HandleReptonCell(audio) { return }

        let (rx, ry) = reptonMapPos()
        let prev = map[ry * 32 + rx]
        map[ry * 32 + rx] = 0xFF
        let diedRock = r3UpdateRocksAndEggs(audio)
        if map[ry * 32 + rx] == 0xFF { map[ry * 32 + rx] = prev }
        if diedRock { return }

        let aligned = (viewY &+ 2) & 3 == 0 && (viewX &+ 2) & 3 == 0
        if r3.levelWon || (!r3.hasTimebomb && diamondsLeft == 0 && aligned) {
            completeCurrentLevel(audio)
            return
        }

        if r3UpdateMonsters(audio) { return }
        if r3UpdateSpirits(audio) { return }
        if r3UpdateFungus(audio) { return }

        if timeLeft > 0 {
            timeLeft -= 1
            if timeLeft == 0 {
                musicEnabled = false
                audio.flushAll()
                applyR3LevelPalette()
                screen.colourMask = 0xF0
                screen.writeStr(9, 19, " Out of time. ")
                mode = .outOfTime(waitVsyncs: 80)
                return
            }
        }
        if timeLeft < 300 {
            if musicNoteIdx & 3 == 0 {
                screen.palette[0] = 7
                if soundOn { audio.sound(0x10, -15, 10, 1) }
            } else {
                applyR3LevelPalette()
            }
        }
        mainLoopCounter &+= 1
    }

    func r3CanEnter(_ obj: UInt8) -> Bool {
        switch obj {
        case R3Obj.EMPTY, R3Obj.GROUND1, R3Obj.GROUND2, R3Obj.DIAMOND, R3Obj.KEY, R3Obj.CROWN,
             R3Obj.TIME_CAPSULE, R3Obj.TRANSPORTER, R3Obj.SKULL, R3Obj.FUNGUS:
            return true
        case R3Obj.TIMEBOMB: return diamondsLeft == 0
        default: return false
        }
    }

    private func r3CheckMovementInput(_ input: InputState) {
        vertDir = 0
        horizDir = 0
        if input.up && r3CanEnter(getR3Obj(Int((viewX &+ 14) >> 2), Int((viewY &+ 13) >> 2))) { vertDir += 1 }
        if input.down && r3CanEnter(getR3Obj(Int((viewX &+ 14) >> 2), Int((viewY &+ 18) >> 2))) { vertDir -= 1 }
        if input.left { horizDir -= 1 }
        if input.right { horizDir += 1 }
        if vertDir != 0 { horizDir = 0 }
    }

    /// Off the map (including Rust's wrapped negative usize) reads as wall.
    @inline(__always) func getR3Obj(_ x: Int, _ y: Int) -> UInt8 {
        x < 0 || y < 0 || x >= 32 || y >= 32 ? R3Obj.WALL : map[y * 32 + x]
    }

    private func r3MoveDown() {
        screen.blankSprite4x4(14, 14)
        viewY &+= 1
        screen.scroll(256)
        drawR3Repton()
        let ty = viewY &+ 31
        for col in 0 ..< 32 { drawR3ScreenCell(col, 31, viewX &+ UInt8(col), ty) }
    }

    private func r3MoveUp() {
        screen.blankSprite4x4(14, 14)
        viewY &-= 1
        screen.scroll(-256)
        drawR3Repton()
        let ty = viewY
        for col in 0 ..< 32 { drawR3ScreenCell(col, 0, viewX &+ UInt8(col), ty) }
    }

    private func r3Push(_ p1x: Int, _ p1y: Int, _ p2x: Int, _ p1: UInt8, _ audio: SoundSink) {
        r3CrushMonsterAt(p2x, p1y, audio)
        map[p1y * 32 + p2x] = p1
        map[p1y * 32 + p1x] = R3Obj.EMPTY
        r3.fallingEgg[p1y * 32 + p2x] = r3.fallingEgg[p1y * 32 + p1x]
        r3.fallingEgg[p1y * 32 + p1x] = false
        drawR3WorldObjectTiles(p1x, p1y)
        drawR3WorldObjectTiles(p2x, p1y)
    }

    private func r3MoveLeft(_ audio: SoundSink) {
        let p1x = Int((viewX &+ 13) >> 2), p1y = Int((viewY &+ 14) >> 2)
        let p1 = getR3Obj(p1x, p1y)
        if p1 == R3Obj.ROCK || p1 == R3Obj.EGG {
            let p2x = Int((viewX &+ 9) >> 2)
            if getR3Obj(p2x, p1y) != R3Obj.EMPTY { return }
            r3Push(p1x, p1y, p2x, p1, audio)
        } else if !r3CanEnter(p1) {
            return
        }
        screen.blankSprite4x4(14, 14)
        viewX &-= 1
        screen.scroll(-8)
        drawR3Repton()
        let tx = viewX
        for row in 0 ..< 32 { drawR3ScreenCell(0, row, tx, viewY &+ UInt8(row)) }
    }

    private func r3MoveRight(_ audio: SoundSink) {
        let p1x = Int((viewX &+ 18) >> 2), p1y = Int((viewY &+ 14) >> 2)
        let p1 = getR3Obj(p1x, p1y)
        if p1 == R3Obj.ROCK || p1 == R3Obj.EGG {
            let p2x = Int((viewX &+ 22) >> 2)
            if getR3Obj(p2x, p1y) != R3Obj.EMPTY { return }
            r3Push(p1x, p1y, p2x, p1, audio)
        } else if !r3CanEnter(p1) {
            return
        }
        screen.blankSprite4x4(14, 14)
        viewX &+= 1
        screen.scroll(8)
        drawR3Repton()
        let tx = viewX &+ 31
        for row in 0 ..< 32 { drawR3ScreenCell(31, row, tx, viewY &+ UInt8(row)) }
    }

    /// Pickups, hazards, the timebomb and transporters under Repton; true if he died or teleported.
    private func r3HandleReptonCell(_ audio: SoundSink) -> Bool {
        let corners = [(viewX &+ 14, viewY &+ 14), (viewX &+ 14, viewY &+ 17), (viewX &+ 17, viewY &+ 14)]
        for (tx, ty) in corners {
            let ox = Int(tx >> 2), oy = Int(ty >> 2)
            if ox >= 32 || oy >= 32 { continue }
            let obj = map[oy * 32 + ox]
            switch obj {
            case R3Obj.EMPTY: break
            case R3Obj.GROUND1, R3Obj.GROUND2:
                addScore(2)
                map[oy * 32 + ox] = R3Obj.EMPTY
            case R3Obj.DIAMOND:
                if diamondsLeft > 0 { diamondsLeft -= 1 }
                addScore(50)
                if soundOn { audio.sound(0x13, 1, 200, 1) }
                map[oy * 32 + ox] = R3Obj.EMPTY
            case R3Obj.KEY:
                addScore(30)
                map[oy * 32 + ox] = R3Obj.EMPTY
                r3UnlockAllSafes(audio)
            case R3Obj.CROWN:
                addScore(500)
                r3.crownsCollected += 1
                if soundOn {
                    audio.sound(0x12, 1, 160, 2)
                    audio.sound(0x13, 1, 210, 2)
                }
                map[oy * 32 + ox] = R3Obj.EMPTY
            case R3Obj.TIME_CAPSULE:
                addScore(10)
                timeLeft = r3.timeLimit
                applyR3LevelPalette()
                if soundOn { audio.sound(0x13, 1, 180, 2) }
                map[oy * 32 + ox] = R3Obj.EMPTY
            case R3Obj.TIMEBOMB:
                if diamondsLeft == 0 {
                    map[oy * 32 + ox] = R3Obj.EMPTY
                    r3.levelWon = true
                    if soundOn { audio.sound(0x13, 1, 220, 3) }
                }
            case R3Obj.SKULL, R3Obj.FUNGUS:
                beginKillRepton(audio)
                return true
            case R3Obj.TRANSPORTER:
                r3UseTransporter(ox, oy, audio, 0)
                return true
            default: break
            }
        }
        return false
    }

    private func r3UnlockAllSafes(_ audio: SoundSink) {
        if soundOn { audio.sound(0x12, 1, 140, 2) }
        for y in (0 ..< 32).reversed() {
            for x in (0 ..< 32).reversed() where map[y * 32 + x] == R3Obj.SAFE {
                map[y * 32 + x] = R3Obj.DIAMOND
                drawR3WorldObjectTiles(x, y)
            }
        }
    }

    func r3UseTransporter(_ sx: Int, _ sy: Int, _ audio: SoundSink, _ depth: UInt8) {
        if depth > 8 { return }
        let found = r3.transporters.first { Int($0.srcX) == sx && Int($0.srcY) == sy }
        map[sy * 32 + sx] = R3Obj.EMPTY
        guard let tr = found else { return }
        feel(.transporter)
        if soundOn {
            audio.sound(0x11, 1, 120, 2)
            audio.sound(0x12, 1, 180, 2)
        }
        let dx = Int(tr.dstX), dy = Int(tr.dstY)
        r3.startX = dx
        r3.startY = dy
        viewX = UInt8(truncatingIfNeeded: dx * 4) &- 14
        viewY = UInt8(truncatingIfNeeded: dy * 4) &- 14
        vertDir = 0
        horizDir = 0
        reptonPose = 10
        switch getR3Obj(dx, dy) {
        case R3Obj.EMPTY:
            if r3HasHostileAt(dx, dy) {
                redrawR3Viewport()
                beginKillRepton(audio)
                return
            }
        case R3Obj.GROUND1, R3Obj.GROUND2:
            addScore(2)
            map[dy * 32 + dx] = R3Obj.EMPTY
        case R3Obj.DIAMOND:
            if diamondsLeft > 0 { diamondsLeft -= 1 }
            addScore(50)
            map[dy * 32 + dx] = R3Obj.EMPTY
        case R3Obj.KEY:
            addScore(30)
            map[dy * 32 + dx] = R3Obj.EMPTY
            r3UnlockAllSafes(audio)
        case R3Obj.CROWN:
            addScore(500)
            r3.crownsCollected += 1
            map[dy * 32 + dx] = R3Obj.EMPTY
        case R3Obj.TIME_CAPSULE:
            addScore(10)
            timeLeft = r3.timeLimit
            map[dy * 32 + dx] = R3Obj.EMPTY
        case R3Obj.TRANSPORTER:
            r3UseTransporter(dx, dy, audio, depth + 1)
            return
        default:
            redrawR3Viewport()
            beginKillRepton(audio)
            return
        }
        redrawR3Viewport()
    }

    private func r3HasHostileAt(_ ox: Int, _ oy: Int) -> Bool {
        r3.monsters.contains { $0.active && Int($0.xpos >> 2) == ox && Int($0.ypos >> 2) == oy }
            || r3.spirits.contains { $0.active && Int($0.xpos >> 2) == ox && Int($0.ypos >> 2) == oy }
    }

    // MARK: - Rocks and eggs

    private func r3MoveFallingObject(_ srcX: Int, _ srcY: Int, _ dstX: Int, _ dstY: Int, _ obj: UInt8,
                                     _ audio: SoundSink) -> Bool {
        map[srcY * 32 + srcX] = R3Obj.EMPTY
        r3.fallingEgg[srcY * 32 + srcX] = false
        r3CrushMonsterAt(dstX, dstY, audio)
        map[dstY * 32 + dstX] = obj
        if obj == R3Obj.EGG { r3.fallingEgg[dstY * 32 + dstX] = true }
        if soundOn {
            let amp = Int16(srcY) / 4 - 15
            audio.sound(0x10, min(max(amp, -15), -1), 4, 2)
        }
        drawR3WorldObjectTiles(srcX, srcY)
        drawR3WorldObjectTiles(dstX, dstY)
        let under = dstY + 1 < 32 ? map[(dstY + 1) * 32 + dstX] : R3Obj.WALL
        if under == 0xFF {
            beginKillRepton(audio)
            return true
        }
        if under != R3Obj.EMPTY { feelThud(dstX, dstY) }
        return false
    }

    private func r3UpdateRocksAndEggs(_ audio: SoundSink) -> Bool {
        for y in (1 ... 25).reversed() {
            for x in (1 ... 28).reversed() {
                let obj = map[y * 32 + x]
                if obj != R3Obj.ROCK && obj != R3Obj.EGG { continue }
                let below = map[(y + 1) * 32 + x]
                if below == R3Obj.EMPTY {
                    if r3MoveFallingObject(x, y, x, y + 1, obj, audio) { return true }
                } else {
                    let canLeft: Bool, canRight: Bool
                    switch below {
                    case R3Obj.ROCK, R3Obj.SKULL, R3Obj.DIAMOND, R3Obj.EGG, R3Obj.KEY, R3Obj.TIMEBOMB:
                        (canLeft, canRight) = (true, true)
                    case R3Obj.WALL_NW, R3Obj.FILLED_NW: (canLeft, canRight) = (true, false)
                    case R3Obj.WALL_NE, R3Obj.FILLED_NE: (canLeft, canRight) = (false, true)
                    default: (canLeft, canRight) = (false, false)
                    }
                    if canLeft && map[y * 32 + x - 1] == R3Obj.EMPTY && map[(y + 1) * 32 + x - 1] == R3Obj.EMPTY {
                        if r3MoveFallingObject(x, y, x - 1, y + 1, obj, audio) { return true }
                    } else if canRight && map[y * 32 + x + 1] == R3Obj.EMPTY && map[(y + 1) * 32 + x + 1] == R3Obj.EMPTY {
                        if r3MoveFallingObject(x, y, x + 1, y + 1, obj, audio) { return true }
                    } else if obj == R3Obj.EGG && r3.fallingEgg[y * 32 + x] {
                        r3.fallingEgg[y * 32 + x] = false
                        r3CrackEgg(x, y, audio)
                    }
                }
            }
        }
        return false
    }

    private func r3CrackEgg(_ ox: Int, _ oy: Int, _ audio: SoundSink) {
        map[oy * 32 + ox] = R3Obj.EMPTY
        drawR3WorldObjectTiles(ox, oy)
        if soundOn { audio.sound(0x10, -12, 8, 2) }
        let m = R3Monster(active: true, xpos: UInt8(truncatingIfNeeded: ox * 4),
                          ypos: UInt8(truncatingIfNeeded: oy * 4), dx: 0, dy: 0, waitCounter: 0)
        if r3.monsters.count < 16 {
            r3.monsters.append(m)
        } else if let slot = r3.monsters.firstIndex(where: { !$0.active }) {
            r3.monsters[slot] = m
        }
    }

    private func r3CrushMonsterAt(_ ox: Int, _ oy: Int, _ audio: SoundSink) {
        var crushed: UInt32 = 0
        for i in r3.monsters.indices where r3.monsters[i].active {
            if Int(r3.monsters[i].xpos >> 2) == ox && Int(r3.monsters[i].ypos >> 2) == oy {
                r3.monsters[i].active = false
                crushed += 1
            }
        }
        if crushed > 0 {
            addScore(500 * crushed)
            if soundOn { audio.sound(0x10, 1, 1, 1) }
        }
    }

    // MARK: - Hatched monsters

    private func r3UpdateMonsters(_ audio: SoundSink) -> Bool {
        let repX = viewX &+ 15, repY = viewY &+ 15
        let mSprite = mainLoopCounter & 0x08 != 0 ? Int(R3Obj.MONSTER2) : Int(R3Obj.MONSTER)
        for i in 0 ..< r3.monsters.count {
            if !r3.monsters[i].active { continue }
            let mx = r3.monsters[i].xpos, my = r3.monsters[i].ypos
            if abs(Int16(mx) - Int16(repX)) <= 3 && abs(Int16(my) - Int16(repY)) <= 3 && r3.monsters[i].waitCounter >= 96 {
                beginKillRepton(audio)
                return true
            }
            if r3.monsters[i].waitCounter < 96 {
                let w = r3.monsters[i].waitCounter
                r3.monsters[i].waitCounter = w > 252 ? 255 : w + 3
                if w < 64, r3.monsters[i].waitCounter >= 64 { feelHatch(Int(mx >> 2), Int(my >> 2)) }
                drawR3WorldSprite(mx, my, r3.monsters[i].waitCounter < 64 ? Int(R3Obj.BROKEN_EGG) : Int(R3Obj.MONSTER))
                continue
            }
            if mx & 3 == 0 && my & 3 == 0 { r3ChooseMonsterDir(i) }
            drawR3WorldObjectTiles(Int(mx >> 2), Int(my >> 2))
            let nx = UInt8(min(max(Int16(mx) + Int16(r3.monsters[i].dx), 4), 112))
            let ny = UInt8(min(max(Int16(my) + Int16(r3.monsters[i].dy), 4), 96))
            r3.monsters[i].xpos = nx
            r3.monsters[i].ypos = ny
            let nox = Int(nx >> 2), noy = Int(ny >> 2)
            let under = getR3Obj(nox, noy)
            if under == R3Obj.ROCK || under == R3Obj.FUNGUS {
                r3.monsters[i].active = false
                addScore(500)
                if soundOn { audio.sound(0x10, 1, 1, 1) }
                drawR3WorldObjectTiles(nox, noy)
                continue
            }
            drawR3WorldSprite(nx, ny, mSprite)
        }
        return false
    }

    private func r3ChooseMonsterDir(_ i: Int) {
        let mx = Int(r3.monsters[i].xpos >> 2), my = Int(r3.monsters[i].ypos >> 2)
        let (rx, ry) = reptonMapPos()
        var bestDx = 0, bestDy = 0
        var bestDist = (mx - rx) * (mx - rx) + (my - ry) * (my - ry)
        for (dx, dy) in [(0, -1), (0, 1), (1, 0), (-1, 0)] {
            if R3Obj.isPassableBySpirit(getR3Obj(mx + dx, my + dy)) {
                let d = (mx + dx - rx) * (mx + dx - rx) + (my + dy - ry) * (my + dy - ry)
                if d < bestDist {
                    bestDist = d
                    bestDx = dx
                    bestDy = dy
                }
            }
        }
        if bestDx == 0 && bestDy == 0 && nextRand() % 16 == 0 {
            if my == ry && R3Obj.isPassableBySpirit(getR3Obj(mx, my + 1)) {
                bestDy = 1
            } else if mx == rx && R3Obj.isPassableBySpirit(getR3Obj(mx + 1, my)) {
                bestDx = 1
            }
        }
        r3.monsters[i].dx = Int8(bestDx)
        r3.monsters[i].dy = Int8(bestDy)
    }

    // MARK: - Spirits and cages

    private func r3SpiritCanEnter(_ x: Int, _ y: Int) -> Bool {
        let obj = getR3Obj(x, y)
        return R3Obj.isPassableBySpirit(obj) || obj == R3Obj.CAGE
    }

    func r3SpiritInitialDir(_ x: Int, _ y: Int) -> SpiritDir {
        let xm = max(x - 1, 0), ym = max(y - 1, 0)
        if !R3Obj.isPassableBySpirit(getR3Obj(xm, y)) && r3SpiritCanEnter(x, ym) { return .north }
        if !R3Obj.isPassableBySpirit(getR3Obj(x, y + 1)) && r3SpiritCanEnter(xm, y) { return .west }
        if !R3Obj.isPassableBySpirit(getR3Obj(x, ym)) && r3SpiritCanEnter(x + 1, y) { return .east }
        if !R3Obj.isPassableBySpirit(getR3Obj(x + 1, y)) && r3SpiritCanEnter(x, y + 1) { return .south }
        return .north
    }

    private func r3ChooseSpiritStep(_ sx: Int, _ sy: Int, _ dir: SpiritDir) -> SpiritDir? {
        if !r3SpiritCanEnter(sx, max(sy - 1, 0)) && !r3SpiritCanEnter(sx + 1, sy)
            && !r3SpiritCanEnter(sx, sy + 1) && !r3SpiritCanEnter(max(sx - 1, 0), sy) {
            return nil
        }
        for cand in [dir.left, dir, dir.right, dir.right.right] {
            let (dx, dy) = cand.delta
            if r3SpiritCanEnter(sx + Int(dx), sy + Int(dy)) { return cand }
        }
        return nil
    }

    private func r3SpiritIntoCage(_ i: Int, _ gx: Int, _ gy: Int, _ audio: SoundSink) {
        map[gy * 32 + gx] = R3Obj.DIAMOND
        r3.spirits[i].active = false
        addScore(500)
        if soundOn { audio.sound(0x13, 1, 210, 2) }
        drawR3WorldObjectTiles(gx, gy)
    }

    func r3UpdateSpirits(_ audio: SoundSink) -> Bool {
        let repX = viewX &+ 15, repY = viewY &+ 15
        for i in 0 ..< r3.spirits.count {
            if !r3.spirits[i].active { continue }
            let sx = r3.spirits[i].xpos, sy = r3.spirits[i].ypos
            if abs(Int16(sx) - Int16(repX)) <= 3 && abs(Int16(sy) - Int16(repY)) <= 3 {
                beginKillRepton(audio)
                return true
            }
            if sx & 3 == 0 && sy & 3 == 0 {
                let gx = Int(sx >> 2), gy = Int(sy >> 2)
                if getR3Obj(gx, gy) == R3Obj.CAGE {
                    r3SpiritIntoCage(i, gx, gy, audio)
                    continue
                }
                if let next = r3ChooseSpiritStep(gx, gy, r3.spirits[i].dir) {
                    let (dx, dy) = next.delta
                    r3.spirits[i].dir = next
                    r3.spirits[i].dx = dx
                    r3.spirits[i].dy = dy
                } else {
                    r3.spirits[i].dx = 0
                    r3.spirits[i].dy = 0
                }
            }
            let ox0 = Int(sx >> 2), oy0 = Int(sy >> 2)
            drawR3WorldObjectTiles(ox0, oy0)
            if sx & 3 != 0 && ox0 + 1 < 32 { drawR3WorldObjectTiles(ox0 + 1, oy0) }
            if sy & 3 != 0 && oy0 + 1 < 32 { drawR3WorldObjectTiles(ox0, oy0 + 1) }

            let nx = UInt8(min(max(Int16(sx) + Int16(r3.spirits[i].dx), 4), 112))
            let ny = UInt8(min(max(Int16(sy) + Int16(r3.spirits[i].dy), 4), 96))
            r3.spirits[i].xpos = nx
            r3.spirits[i].ypos = ny
            if nx & 3 == 0 && ny & 3 == 0 {
                r3.spirits[i].frame &+= 1
                let gx = Int(nx >> 2), gy = Int(ny >> 2)
                if getR3Obj(gx, gy) == R3Obj.CAGE {
                    r3SpiritIntoCage(i, gx, gy, audio)
                    continue
                }
            }
            drawR3WorldSprite(nx, ny, r3.spirits[i].frame & 1 == 0 ? Int(R3Obj.SPIRIT) : Int(R3Obj.SPIRIT2))
            if abs(Int16(nx) - Int16(repX)) <= 3 && abs(Int16(ny) - Int16(repY)) <= 3 {
                beginKillRepton(audio)
                return true
            }
        }
        return false
    }

    // MARK: - Fungus

    private func r3UpdateFungus(_ audio: SoundSink) -> Bool {
        if r3.fungusGrace > 0 {
            r3.fungusGrace -= 1
            return false
        }
        r3.fungusTick &+= 1
        if r3.fungusTick < 60 { return false }
        r3.fungusTick = 0
        var cells: [(Int, Int)] = []
        for y in 1 ... R3_MAP_H {
            for x in 1 ... R3_MAP_W where map[y * 32 + x] == R3Obj.FUNGUS { cells.append((x, y)) }
        }
        if cells.isEmpty { return false }
        let (rx, ry) = reptonMapPos()
        for (fx, fy) in cells {
            if nextRand() % 100 >= 12 { continue }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let nx = fx + dx, ny = fy + dy
                if nx == rx && ny == ry {
                    map[ny * 32 + nx] = R3Obj.FUNGUS
                    drawR3WorldObjectTiles(nx, ny)
                    beginKillRepton(audio)
                    return true
                }
                let target = getR3Obj(nx, ny)
                if target == R3Obj.EMPTY || R3Obj.isEarth(target) {
                    r3CrushMonsterAt(nx, ny, audio)
                    map[ny * 32 + nx] = R3Obj.FUNGUS
                    drawR3WorldObjectTiles(nx, ny)
                    return false
                }
            }
        }
        return false
    }

    func completeCurrentLevel(_ audio: SoundSink) {
        musicEnabled = false
        audio.flushAll()
        let pid = currentPackId
        let n = currentNumLevels
        if progress.markCompletedIn(pid, level, n) { progress.save() }
        level += 1
        if level >= n {
            renderCompletedScreen()
            mode = .completed
        } else {
            loadLevel(level)
            resetLifeState()
            beginDissolve(.status)
        }
    }
}
