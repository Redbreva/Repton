// Repton Two's world, as v1.0 ran it (src/bin/repton2/world.rs): all 16 screens live at once, the
// world-wide counters, the jigsaw built up on screen A, the skull pairs that open as each counter
// reaches zero, the meteors over screen A, and the whole world saved to "Repton Two/savegame.bin".

import Foundation

public struct R2Input {
    public var up = false, down = false, left = false, right = false
    public var spacePressed = false, returnPressed = false, escapePressed = false, mapPressed = false
    public var savePressed = false, restartPressed = false
    public var soundOnPressed = false, soundOffPressed = false, musicOnPressed = false, musicOffPressed = false
    public var leftPressed = false, rightPressed = false
    public init() {}
}

public enum R2SpiritDir: Equatable {
    case north, east, south, west

    var delta: (Int8, Int8) {
        switch self {
        case .north: return (0, -1)
        case .east: return (1, 0)
        case .south: return (0, 1)
        case .west: return (-1, 0)
        }
    }

    var left: R2SpiritDir {
        switch self {
        case .north: return .west
        case .east: return .north
        case .south: return .east
        case .west: return .south
        }
    }

    var right: R2SpiritDir {
        switch self {
        case .north: return .east
        case .east: return .south
        case .south: return .west
        case .west: return .north
        }
    }
}

public struct R2Spirit {
    public var active: Bool
    public var xpos: UInt8, ypos: UInt8
    public var dx: Int8, dy: Int8
    public var dir: R2SpiritDir
    public var frame: UInt8
}

public struct R2Monster {
    public var active = false
    public var xpos: UInt8 = 0, ypos: UInt8 = 0
    public var dx: Int8 = 0, dy: Int8 = 0
    public var waitCounter: UInt8 = 0
}

public struct R2Meteor {
    public var active = false
    /// 128 x 128 sub-tile coordinates.
    public var xpos: UInt8 = 0, ypos: UInt8 = 0
}

/// One screen of the world, kept while Repton is elsewhere.
public struct R2ScreenState {
    public var tiles: [UInt8]
    public var spirits: [R2Spirit]
    public var monsters: [R2Monster]
    public var fallingEgg: [Bool]
    public var visited: Bool
}

public struct R2Counters: Equatable {
    public var diamonds: UInt32 = 0, earth: UInt32 = 0, monsters: UInt32 = 0
    public var puzzlePieces: UInt32 = 0, transporters: UInt32 = 0
}

public enum R2Mode: Equatable {
    case status
    case playing
    case dying(step: UInt8, waitVsyncs: UInt8)
    case miniMap(peekScreen: Int)
    case completed
}

/// The skull pairs on screen A.
let R2_SKULLS_MONSTERS = [(1, 1), (1, 5)]
let R2_SKULLS_DIAMONDS = [(3, 1), (3, 5)]
let R2_SKULLS_EARTH = [(5, 1), (5, 5)]
let R2_SKULLS_PUZZLES = [(7, 1), (7, 5)]
let R2_SKULLS_TRANSPORTERS = [(9, 1), (9, 5)]

public final class Repton2Game {
    public var screen = BbcScreen()
    /// The app's title, in the block letters the other games use; without it, v1.0's brick one (see ReptonGame).
    let blockTitle: Bool
    public var mode = R2Mode.status
    /// For the controller's rumble: see Jolt.swift
    var jolt: Jolt?

    public var screens: [R2ScreenState] = []
    public var transporters: [R2Transporter] = []
    public var puzzlePieces: [R2PuzzlePiece] = []
    public var currentScreen = 0
    public var respawnScreen = 0
    public var respawnX = R2_START_X
    public var respawnY = R2_START_Y

    public var counters = R2Counters()
    public var score: UInt32 = 0
    public var hiScore: UInt32 = 0
    /// 3 means four lives left.
    public var lives: Int32 = 3
    public var saveFlash: UInt8 = 0

    /// The top-left of the view in 128 x 128 sub-tile coordinates.
    public var viewX: UInt8 = 0
    public var viewY: UInt8 = 0
    public var vertDir: Int8 = 0
    public var horizDir: Int8 = 0
    /// Playing sprite index (0x12...0x1E, or 0x00...0x05 while dying).
    public var reptonSprite = 0x13
    public var idleCounter: UInt8 = 0
    public var mainLoopCounter: UInt8 = 0
    var tickDivider: UInt8 = 0

    public var meteors = [R2Meteor](repeating: R2Meteor(), count: 4)

    public var soundOn = true
    public var musicOn = true
    var musicRateCycle: UInt8 = 0xFF
    var musicNoteIdx: UInt8 = 0xFF
    var musicEnabled = false
    var mapReturnToPlay = false

    var rng: UInt32 = 0x1985_2222

    /// Not in v1.0 (added in 2.0): let Repton back out when he is stuck between tiles (see
    /// stepGameplay). On in the app; the trace turns it off to compare with v1.0.
    public var backOutWhenStuck = true

    /// A fresh world, then the saved one if there is a save, on the status screen.
    public convenience init(blockTitle: Bool = false) {
        self.init(fresh: (), blockTitle: blockTitle)
        _ = loadWorldFromDisk()
        renderStatusScreen()
    }

    /// v1.0's build_fresh_world.
    init(fresh: (), blockTitle: Bool = false) {
        self.blockTitle = blockTitle
        var built: [R2ScreenState] = r2DecodeAllScreens().enumerated().map { sidx, raw in
            var tiles = raw
            var spirits: [R2Spirit] = []
            if sidx > 0 {
                for y in 0 ..< 32 {
                    for x in 0 ..< 32 where tiles[y * 32 + x] == R2Obj.spiritOrFinish {
                        tiles[y * 32 + x] = R2Obj.empty
                        spirits.append(R2Spirit(active: true, xpos: UInt8(truncatingIfNeeded: x * 4),
                                                ypos: UInt8(truncatingIfNeeded: y * 4), dx: 0, dy: 0,
                                                dir: .north, frame: 0))
                    }
                }
            }
            return R2ScreenState(tiles: tiles, spirits: spirits, monsters: [],
                                 fallingEgg: [Bool](repeating: false, count: 1024), visited: sidx == 0)
        }
        let trs = r2DecodeTransporters()
        let pzs = r2DecodePuzzlePieces()
        for tr in trs {
            let s = Int(tr.srcScreen), x = Int(tr.srcX), y = Int(tr.srcY)
            if s < R2_NUM_SCREENS && x < 32 && y < 32 { built[s].tiles[y * 32 + x] = R2Obj.transporter }
        }
        for (i, pz) in pzs.enumerated() {
            let s = Int(pz.screen), x = Int(pz.x), y = Int(pz.y)
            if s < R2_NUM_SCREENS && x < 32 && y < 32 {
                built[s].tiles[y * 32 + x] = R2Obj.firstPuzzle &+ UInt8(truncatingIfNeeded: i)
            }
        }
        for si in built.indices {
            for pi in built[si].spirits.indices {
                let sp = built[si].spirits[pi]
                built[si].spirits[pi].dir = r2InitialSpiritDir(built[si].tiles, Int(sp.xpos >> 2), Int(sp.ypos >> 2))
            }
        }
        screens = built
        transporters = trs
        puzzlePieces = pzs
        viewX = UInt8(truncatingIfNeeded: R2_START_X * 4) &- 14
        viewY = UInt8(truncatingIfNeeded: R2_START_Y * 4) &- 14
        recomputeGlobalCounters()
        updateGuardianSkulls()
    }

    /// Every field of `g` copied in (v1.0's `*self = Self::build_fresh_world()`).
    private func assign(_ g: Repton2Game) {
        screen = g.screen; mode = g.mode
        screens = g.screens; transporters = g.transporters; puzzlePieces = g.puzzlePieces
        currentScreen = g.currentScreen; respawnScreen = g.respawnScreen
        respawnX = g.respawnX; respawnY = g.respawnY
        counters = g.counters; score = g.score; hiScore = g.hiScore; lives = g.lives; saveFlash = g.saveFlash
        viewX = g.viewX; viewY = g.viewY; vertDir = g.vertDir; horizDir = g.horizDir
        reptonSprite = g.reptonSprite; idleCounter = g.idleCounter; mainLoopCounter = g.mainLoopCounter
        tickDivider = g.tickDivider; meteors = g.meteors
        soundOn = g.soundOn; musicOn = g.musicOn
        musicRateCycle = g.musicRateCycle; musicNoteIdx = g.musicNoteIdx; musicEnabled = g.musicEnabled
        mapReturnToPlay = g.mapReturnToPlay; rng = g.rng
    }

    public var currentTiles: [UInt8] { screens[currentScreen].tiles }

    public var currentScreenLetter: Character { Character(UnicodeScalar(UInt8(65) &+ UInt8(truncatingIfNeeded: currentScreen))) }

    public func reptonMapPos() -> (Int, Int) {
        let ox = Int((viewX &+ 15) >> 2), oy = Int((viewY &+ 15) >> 2)
        return (min(ox, 31), min(oy, 31))
    }

    public func activeSpirits() -> [(UInt8, UInt8, UInt8)] {
        screens[currentScreen].spirits.filter { $0.active }.map { ($0.xpos, $0.ypos, $0.frame) }
    }

    public func activeMonsters() -> [(UInt8, UInt8, UInt8)] {
        screens[currentScreen].monsters.filter { $0.active }.map { ($0.xpos, $0.ypos, $0.waitCounter) }
    }

    public func activeMeteors() -> [(UInt8, UInt8)] {
        if currentScreen != 0 { return [] }
        return meteors.filter { $0.active }.map { ($0.xpos, $0.ypos) }
    }

    public func recomputeGlobalCounters() {
        var diamonds: UInt32 = 0, earth: UInt32 = 0, monsters: UInt32 = 0
        for scr in screens {
            for t in scr.tiles {
                if t == R2Obj.diamond || t == R2Obj.safe || t == R2Obj.cage {
                    diamonds &+= 1
                } else if R2Obj.isEarth(t) {
                    earth &+= 1
                } else if t == R2Obj.egg {
                    monsters &+= 1
                }
            }
            monsters &+= UInt32(scr.monsters.filter { $0.active }.count)
        }
        var c = R2Counters()
        c.diamonds = diamonds
        c.earth = earth
        c.monsters = monsters
        c.puzzlePieces = UInt32(puzzlePieces.filter { !$0.collected }.count)
        c.transporters = UInt32(transporters.filter { !$0.used }.count)
        counters = c
    }

    /// Open each skull pair on screen A once its counter is zero (one or none for the jigsaw,
    /// since the last piece is behind them).
    public func updateGuardianSkulls() {
        let checks: [(Bool, [(Int, Int)])] = [
            (counters.monsters == 0, R2_SKULLS_MONSTERS),
            (counters.diamonds == 0, R2_SKULLS_DIAMONDS),
            (counters.earth == 0, R2_SKULLS_EARTH),
            (counters.puzzlePieces <= 1, R2_SKULLS_PUZZLES),
            (counters.transporters == 0, R2_SKULLS_TRANSPORTERS),
        ]
        for (unlocked, pair) in checks where unlocked {
            for (x, y) in pair where screens[0].tiles[y * 32 + x] == R2Obj.skull {
                screens[0].tiles[y * 32 + x] = R2Obj.empty
                if currentScreen == 0 { drawWorldObject(x, y) }
            }
        }
    }

    public func stripState(controllerConnected: Bool, useController: Bool, padStyle: PadStyle,
                           fullscreen: Bool, hires: Bool) -> StripState {
        var st = StripState()
        st.soundOn = soundOn
        st.musicOn = musicOn
        st.inGame = mode == .playing
        st.onStatus = mode == .status
        st.canPassword = mode == .status || mode == .playing
        st.onPassword = false
        st.canMap = true
        if case .miniMap = mode { st.onMap = true } else { st.onMap = false }
        st.controllerConnected = controllerConnected
        st.useController = useController
        st.padStyle = padStyle
        st.fullscreen = fullscreen
        st.hires = hires
        return st
    }

    public func handleStripAction(_ action: StripAction, _ audio: SoundSink) {
        switch action {
        case .playSpace:
            switch mode {
            case .status: enterPlay()
            case .miniMap: closeMinimap()
            case .completed: restartWorld()
            default: break
            }
        case .statusReturn:
            if mode == .playing {
                musicEnabled = false
                audio.flushAll()
                _ = saveWorldToDisk()
                renderStatusScreen()
                mode = .status
            }
        case .showMap:
            switch mode {
            case .status:
                mapReturnToPlay = false
                openMinimap()
            case .playing:
                mapReturnToPlay = true
                musicEnabled = false
                audio.flushAll()
                openMinimap()
            case .miniMap: closeMinimap()
            default: break
            }
        case .password:
            if saveWorldToDisk() {
                saveFlash = 60
                if soundOn { audio.sound(0x13, 1, 190, 2) }
                if mode == .status { renderStatusScreen() }
            }
        case .toggleSound:
            soundOn.toggle()
            if !soundOn { audio.flushAll() }
            if mode == .status { renderStatusScreen() }
        case .toggleMusic:
            musicOn.toggle()
            if !musicOn { audio.flushAll() }
            if mode == .status { renderStatusScreen() }
        case .killRepton:
            if mode == .playing { beginKillRepton(audio) }
        case .restart:
            musicEnabled = false
            audio.flushAll()
            restartWorld()
        default: break
        }
    }

    public func restartWorld() {
        let hi = hiScore, s = soundOn, m = musicOn
        assign(Repton2Game(fresh: ()))
        hiScore = hi
        soundOn = s
        musicOn = m
        renderStatusScreen()
    }

    private func enterPlay() {
        screen.setR3Palette(r2ScreenPalette(currentScreen))
        redrawViewport()
        musicEnabled = true
        tickDivider = 0
        mode = .playing
    }

    private func openMinimap() {
        let scr = currentScreen
        mode = .miniMap(peekScreen: scr)
        renderMinimap(scr)
    }

    private func closeMinimap() {
        if mapReturnToPlay {
            mapReturnToPlay = false
            enterPlay()
        } else {
            renderStatusScreen()
            mode = .status
        }
    }

    public func tickVsync(_ input: R2Input, _ audio: SoundSink) {
        if saveFlash > 0 { saveFlash -= 1 }

        if musicEnabled && mode == .playing {
            musicRateCycle &+= 1
            if musicRateCycle & 0x07 == 0 {
                musicNoteIdx &+= 1
                if soundOn && musicOn {
                    let n2 = r2MusicCh2(Int(musicNoteIdx)), n3 = r2MusicCh3(Int(musicNoteIdx))
                    if n2 != 0 { audio.sound(0x12, 1, n2, 1) }
                    if n3 != 0 { audio.sound(0x13, 1, n3, 1) }
                }
            }
        }

        if input.soundOffPressed {
            soundOn = false
            audio.flushAll()
        }
        if input.soundOnPressed { soundOn = true }
        if input.musicOffPressed {
            musicOn = false
            audio.flushAll()
        }
        if input.musicOnPressed { musicOn = true }
        if input.restartPressed {
            musicEnabled = false
            audio.flushAll()
            restartWorld()
            return
        }

        switch mode {
        case .status:
            if input.spacePressed {
                enterPlay()
            } else if input.mapPressed {
                mapReturnToPlay = false
                openMinimap()
            } else if input.savePressed && saveWorldToDisk() {
                saveFlash = 60
                renderStatusScreen()
            }

        case .playing:
            if input.returnPressed {
                musicEnabled = false
                audio.flushAll()
                _ = saveWorldToDisk()
                renderStatusScreen()
                mode = .status
                return
            }
            if input.mapPressed {
                mapReturnToPlay = true
                musicEnabled = false
                audio.flushAll()
                openMinimap()
                return
            }
            if input.escapePressed {
                beginKillRepton(audio)
                return
            }
            tickDivider ^= 1
            if tickDivider == 0 { stepGameplay(input, audio) }

        case let .dying(step, waitVsyncs):
            if waitVsyncs > 0 {
                mode = .dying(step: step, waitVsyncs: waitVsyncs - 1)
            } else if step < 6 {
                reptonSprite = Int(5 - step)
                drawRepton()
                mode = .dying(step: step + 1, waitVsyncs: 6)
            } else {
                lives &-= 1
                if lives < 0 {
                    restartWorld()
                } else {
                    currentScreen = respawnScreen
                    viewX = UInt8(truncatingIfNeeded: respawnX * 4) &- 14
                    viewY = UInt8(truncatingIfNeeded: respawnY * 4) &- 14
                    vertDir = 0
                    horizDir = 0
                    reptonSprite = 0x13
                    meteors = [R2Meteor](repeating: R2Meteor(), count: 4)
                    renderStatusScreen()
                    mode = .status
                }
            }

        case let .miniMap(peek):
            mainLoopCounter &+= 1
            if peek == currentScreen {
                let (rx, ry) = reptonMapPos()
                screen.drawMinimapMarker(rx, ry, mainLoopCounter & 0x10 == 0)
            }
            if input.leftPressed {
                let prev = stepVisitedScreen(peek, -1)
                mode = .miniMap(peekScreen: prev)
                renderMinimap(prev)
            } else if input.rightPressed {
                let next = stepVisitedScreen(peek, 1)
                mode = .miniMap(peekScreen: next)
                renderMinimap(next)
            } else if input.returnPressed {
                mapReturnToPlay = false
                renderStatusScreen()
                mode = .status
            } else if input.spacePressed || input.mapPressed {
                closeMinimap()
            }

        case .completed:
            if input.spacePressed { restartWorld() }
        }
    }

    private func stepVisitedScreen(_ cur: Int, _ delta: Int) -> Int {
        var idx = cur
        for _ in 0 ..< R2_NUM_SCREENS {
            idx = ((idx + delta) % R2_NUM_SCREENS + R2_NUM_SCREENS) % R2_NUM_SCREENS
            if screens[idx].visited { return idx }
        }
        return cur
    }

    private func addScore(_ pts: UInt32) {
        score = min(score &+ pts, 999_999)
        if score > hiScore { hiScore = score }
    }

    private func nextRand() -> UInt8 {
        rng = rng &* 1_664_525 &+ 1_013_904_223
        return UInt8(truncatingIfNeeded: rng >> 24)
    }

    private func beginKillRepton(_ audio: SoundSink) {
        musicEnabled = false
        if soundOn { audio.sound(0x10, -15, 6, 2) }
        mode = .dying(step: 0, waitVsyncs: 4)
        feel(.death)
    }

    @inline(__always) private func getObj(_ x: Int, _ y: Int) -> UInt8 {
        if x < 0 || x >= 32 || y < 0 || y >= 32 { return R2Obj.wallFirst }
        return screens[currentScreen].tiles[y * 32 + x]
    }

    @inline(__always) private func setObj(_ x: Int, _ y: Int, _ v: UInt8) {
        if x >= 0 && x < 32 && y >= 0 && y < 32 { screens[currentScreen].tiles[y * 32 + x] = v }
    }

    private func canEnter(_ o: UInt8) -> Bool {
        R2Obj.isEmpty(o) || R2Obj.isEarth(o) || R2Obj.isPuzzle(o)
            || o == R2Obj.diamond || o == R2Obj.key || o == R2Obj.skull || o == R2Obj.spiritOrFinish
            || o == R2Obj.statusTrigger || o == R2Obj.transporter
    }

    // MARK: - One gameplay step (25 Hz)

    func stepGameplay(_ input: R2Input, _ audio: SoundSink) {
        if (viewX &+ 2) & 3 == 0 && (viewY &+ 2) & 3 == 0 {
            vertDir = 0
            horizDir = 0
            let upX = Int((viewX &+ 14) >> 2), upY = Int((viewY &+ 13) >> 2)
            if input.up && canEnter(getObj(upX, upY)) { vertDir += 1 }
            let dnX = Int((viewX &+ 14) >> 2), dnY = Int((viewY &+ 18) >> 2)
            if input.down && canEnter(getObj(dnX, dnY)) { vertDir -= 1 }
            if input.left { horizDir -= 1 }
            if input.right { horizDir += 1 }
            if vertDir != 0 { horizDir = 0 }
        }

        if vertDir > 0 {
            moveUp()
        } else if vertDir < 0 {
            moveDown()
        }
        let aligned = (viewX &+ 2) & 3 == 0 && (viewY &+ 2) & 3 == 0
        var moved = false
        if horizDir < 0 {
            moved = moveLeft(audio)
        } else if horizDir > 0 {
            moved = moveRight(audio)
        }
        // Not in v1.0 (added in 2.0): v1.0 chooses a direction only when Repton is lined up on a
        // tile, so a rock landing in front of him between tiles left him stuck for good. Now the
        // opposite key walks him back the way he came, which is always clear.
        if backOutWhenStuck && !moved && !aligned {
            if horizDir < 0 && input.right && !input.left {
                horizDir = 1
                moveRight(audio)
            } else if horizDir > 0 && input.left && !input.right {
                horizDir = -1
                moveLeft(audio)
            }
        }

        if vertDir != 0 {
            reptonSprite = 0x15 + Int((viewY >> 2) & 1)
        } else if horizDir != 0 {
            let phase = Int((viewX >> 1) & 3)
            reptonSprite = horizDir < 0 ? 0x1B + phase : 0x1A - phase
        }

        if vertDir != 0 || horizDir != 0 {
            idleCounter = 0
        } else if idleCounter >= 120 {
            let idle = [0x13, 0x14, 0x13, 0x12]
            reptonSprite = idle[Int((mainLoopCounter >> 4) & 3)]
            drawRepton()
        } else {
            idleCounter &+= 1
        }

        if handleReptonCell(audio) { return }

        let (rx, ry) = reptonMapPos()
        let prev = getObj(rx, ry)
        setObj(rx, ry, R2Obj.reptonMarker)
        let diedRock = updateRocksAndEggs(audio)
        if getObj(rx, ry) == R2Obj.reptonMarker { setObj(rx, ry, prev) }
        if diedRock { return }

        if updateMonsters(audio) { return }
        if updateSpirits(audio) { return }
        if currentScreen == 0 && updateMeteors(audio) { return }

        mainLoopCounter &+= 1
    }

    private func moveDown() {
        screen.blankSprite4x4(14, 14)
        viewY &+= 1
        screen.scroll(256)
        drawRepton()
        let bottom = viewY &+ 31
        for col in 0 ..< 32 { drawScreenCell(col, 31, viewX &+ UInt8(col), bottom) }
    }

    private func moveUp() {
        screen.blankSprite4x4(14, 14)
        viewY &-= 1
        screen.scroll(-256)
        drawRepton()
        let top = viewY
        for col in 0 ..< 32 { drawScreenCell(col, 0, viewX &+ UInt8(col), top) }
    }

    /// True when Repton moved.
    @discardableResult
    private func moveLeft(_ audio: SoundSink) -> Bool {
        let p1x = Int((viewX &+ 13) >> 2), p1y = Int((viewY &+ 14) >> 2)
        let p1 = getObj(p1x, p1y)
        if p1 == R2Obj.rock || p1 == R2Obj.egg {
            let p2x = Int((viewX &+ 9) >> 2)
            if !R2Obj.isEmpty(getObj(p2x, p1y)) { return false }
            crushMonsterAt(p2x, p1y, audio)
            setObj(p2x, p1y, p1)
            setObj(p1x, p1y, R2Obj.empty)
            drawWorldObject(p1x, p1y)
            drawWorldObject(p2x, p1y)
        } else if !canEnter(p1) {
            return false
        }
        screen.blankSprite4x4(14, 14)
        viewX &-= 1
        screen.scroll(-8)
        drawRepton()
        let left = viewX
        for row in 0 ..< 32 { drawScreenCell(0, row, left, viewY &+ UInt8(row)) }
        return true
    }

    /// True when Repton moved.
    @discardableResult
    private func moveRight(_ audio: SoundSink) -> Bool {
        let p1x = Int((viewX &+ 18) >> 2), p1y = Int((viewY &+ 14) >> 2)
        let p1 = getObj(p1x, p1y)
        if p1 == R2Obj.rock || p1 == R2Obj.egg {
            let p2x = Int((viewX &+ 22) >> 2)
            if !R2Obj.isEmpty(getObj(p2x, p1y)) { return false }
            crushMonsterAt(p2x, p1y, audio)
            setObj(p2x, p1y, p1)
            setObj(p1x, p1y, R2Obj.empty)
            drawWorldObject(p1x, p1y)
            drawWorldObject(p2x, p1y)
        } else if !canEnter(p1) {
            return false
        }
        screen.blankSprite4x4(14, 14)
        viewX &+= 1
        screen.scroll(8)
        drawRepton()
        let right = viewX &+ 31
        for row in 0 ..< 32 { drawScreenCell(31, row, right, viewY &+ UInt8(row)) }
        return true
    }

    /// Pickups, jigsaw pieces, transporters, the status trigger, skulls and the finish. True when
    /// the step ends here.
    private func handleReptonCell(_ audio: SoundSink) -> Bool {
        let corners: [(UInt8, UInt8)] = [
            (viewX &+ 14, viewY &+ 14),
            (viewX &+ 14, viewY &+ 17),
            (viewX &+ 17, viewY &+ 14),
        ]
        var changedGlobal = false
        for (tx, ty) in corners {
            let ox = Int(tx >> 2), oy = Int(ty >> 2)
            if ox >= 32 || oy >= 32 { continue }
            let obj = getObj(ox, oy)
            if R2Obj.isEmpty(obj) { continue }
            if R2Obj.isEarth(obj) {
                setObj(ox, oy, R2Obj.empty)
                addScore(1)
                changedGlobal = true
            } else if obj == R2Obj.diamond {
                setObj(ox, oy, R2Obj.empty)
                addScore(50)
                if soundOn { audio.sound(0x13, 1, 200, 1) }
                changedGlobal = true
            } else if obj == R2Obj.key {
                setObj(ox, oy, R2Obj.empty)
                addScore(30)
                unlockSafesOnCurrentScreen(audio)
            } else if R2Obj.isPuzzle(obj) {
                let idx = Int(obj - R2Obj.firstPuzzle)
                setObj(ox, oy, R2Obj.empty)
                collectPuzzlePiece(idx, audio)
                changedGlobal = true
            } else if obj == R2Obj.skull {
                beginKillRepton(audio)
                return true
            } else if obj == R2Obj.statusTrigger {
                musicEnabled = false
                audio.flushAll()
                recomputeGlobalCounters()
                updateGuardianSkulls()
                renderStatusScreen()
                mode = .status
                return true
            } else if obj == R2Obj.spiritOrFinish && currentScreen == 0 {
                musicEnabled = false
                audio.flushAll()
                addScore(5000)
                renderCompletedScreen()
                mode = .completed
                return true
            } else if obj == R2Obj.transporter {
                useTransporter(ox, oy, audio)
                return true
            }
        }
        if changedGlobal {
            recomputeGlobalCounters()
            updateGuardianSkulls()
        }
        return false
    }

    public func collectPuzzlePiece(_ idx: Int, _ audio: SoundSink) {
        if idx >= R2_NUM_PUZZLE_PIECES || puzzlePieces[idx].collected { return }
        puzzlePieces[idx].collected = true
        let dx = Int(puzzlePieces[idx].dstX), dy = Int(puzzlePieces[idx].dstY)
        if dx < 32 && dy < 32 {
            screens[0].tiles[dy * 32 + dx] = R2Obj.firstPuzzle &+ UInt8(truncatingIfNeeded: idx)
            if currentScreen == 0 { drawWorldObject(dx, dy) }
        }
        addScore(250)
        if soundOn {
            audio.sound(0x12, 1, 160, 2)
            audio.sound(0x13, 1, 210, 2)
        }
        recomputeGlobalCounters()
        updateGuardianSkulls()
    }

    private func unlockSafesOnCurrentScreen(_ audio: SoundSink) {
        if soundOn { audio.sound(0x12, 1, 140, 2) }
        for y in 0 ..< 32 {
            for x in 0 ..< 32 where screens[currentScreen].tiles[y * 32 + x] == R2Obj.safe {
                screens[currentScreen].tiles[y * 32 + x] = R2Obj.diamond
                drawWorldObject(x, y)
            }
        }
    }

    public func useTransporter(_ sx: Int, _ sy: Int, _ audio: SoundSink) {
        let cur = UInt8(truncatingIfNeeded: currentScreen)
        let found = transporters.firstIndex { $0.srcScreen == cur && Int($0.srcX) == sx && Int($0.srcY) == sy }
        setObj(sx, sy, R2Obj.empty)
        guard let idx = found else { return }
        transporters[idx].used = true
        feel(.transporter)
        let dstScr = Int(transporters[idx].dstScreen)
        let dstX = Int(transporters[idx].dstX), dstY = Int(transporters[idx].dstY)
        if soundOn {
            audio.sound(0x11, 1, 120, 2)
            audio.sound(0x12, 1, 180, 2)
        }
        currentScreen = min(dstScr, R2_NUM_SCREENS - 1)
        screens[currentScreen].visited = true
        respawnScreen = currentScreen
        respawnX = dstX
        respawnY = dstY
        viewX = UInt8(truncatingIfNeeded: dstX * 4) &- 14
        viewY = UInt8(truncatingIfNeeded: dstY * 4) &- 14
        vertDir = 0
        horizDir = 0
        reptonSprite = 0x13
        meteors = [R2Meteor](repeating: R2Meteor(), count: 4)
        recomputeGlobalCounters()
        updateGuardianSkulls()
        _ = saveWorldToDisk()
        screen.setR3Palette(r2ScreenPalette(currentScreen))
        redrawViewport()
    }

    // MARK: - Rocks, eggs, monsters, spirits, meteors

    private func moveFallingObj(_ srcX: Int, _ srcY: Int, _ dstX: Int, _ dstY: Int, _ obj: UInt8,
                                _ audio: SoundSink) -> Bool {
        setObj(srcX, srcY, R2Obj.empty)
        screens[currentScreen].fallingEgg[srcY * 32 + srcX] = false
        crushMonsterAt(dstX, dstY, audio)
        setObj(dstX, dstY, obj)
        if obj == R2Obj.egg { screens[currentScreen].fallingEgg[dstY * 32 + dstX] = true }
        if soundOn {
            let amp = Int16(srcY) / 4 - 15
            audio.sound(0x10, min(max(amp, -15), -1), 4, 2)
        }
        drawWorldObject(srcX, srcY)
        drawWorldObject(dstX, dstY)
        let under = getObj(dstX, dstY + 1)
        if under == R2Obj.reptonMarker {
            beginKillRepton(audio)
            return true
        }
        if !R2Obj.isEmpty(under) { feelThud(dstX, dstY) }
        return false
    }

    private func updateRocksAndEggs(_ audio: SoundSink) -> Bool {
        for y in stride(from: 30, through: 0, by: -1) {
            for x in stride(from: 31, through: 0, by: -1) {
                let obj = getObj(x, y)
                if obj != R2Obj.rock && obj != R2Obj.egg { continue }
                let below = getObj(x, y + 1)
                if R2Obj.isEmpty(below) {
                    if moveFallingObj(x, y, x, y + 1, obj, audio) { return true }
                } else {
                    let c = r2Curvedness(below)
                    let canLeft = c == 3 || c == 2
                    let canRight = c == 3 || c == 0
                    if canLeft && x > 0 && R2Obj.isEmpty(getObj(x - 1, y)) && R2Obj.isEmpty(getObj(x - 1, y + 1)) {
                        if moveFallingObj(x, y, x - 1, y + 1, obj, audio) { return true }
                    } else if canRight && x < 31 && R2Obj.isEmpty(getObj(x + 1, y))
                        && R2Obj.isEmpty(getObj(x + 1, y + 1)) {
                        if moveFallingObj(x, y, x + 1, y + 1, obj, audio) { return true }
                    } else if obj == R2Obj.egg && screens[currentScreen].fallingEgg[y * 32 + x] {
                        screens[currentScreen].fallingEgg[y * 32 + x] = false
                        crackEgg(x, y, audio)
                    }
                }
            }
        }
        return false
    }

    private func crackEgg(_ ox: Int, _ oy: Int, _ audio: SoundSink) {
        setObj(ox, oy, R2Obj.empty)
        drawWorldObject(ox, oy)
        if soundOn { audio.sound(0x10, -12, 8, 2) }
        var m = R2Monster()
        m.active = true
        m.xpos = UInt8(truncatingIfNeeded: ox * 4)
        m.ypos = UInt8(truncatingIfNeeded: oy * 4)
        screens[currentScreen].monsters.append(m)
    }

    private func crushMonsterAt(_ ox: Int, _ oy: Int, _ audio: SoundSink) {
        var crushed: UInt32 = 0
        for i in screens[currentScreen].monsters.indices {
            let m = screens[currentScreen].monsters[i]
            if m.active && Int(m.xpos >> 2) == ox && Int(m.ypos >> 2) == oy {
                screens[currentScreen].monsters[i].active = false
                crushed += 1
            }
        }
        if crushed > 0 {
            addScore(500 &* crushed)
            if soundOn { audio.sound(0x10, 1, 1, 1) }
            recomputeGlobalCounters()
            updateGuardianSkulls()
        }
    }

    private func updateMonsters(_ audio: SoundSink) -> Bool {
        let repX = viewX &+ 15, repY = viewY &+ 15
        let mSp = mainLoopCounter & 0x08 != 0 ? 0x11 : 0x10
        let count = screens[currentScreen].monsters.count
        for i in 0 ..< count {
            if !screens[currentScreen].monsters[i].active { continue }
            let mx = screens[currentScreen].monsters[i].xpos
            let my = screens[currentScreen].monsters[i].ypos
            let wait = screens[currentScreen].monsters[i].waitCounter

            if abs(Int16(mx) - Int16(repX)) <= 3 && abs(Int16(my) - Int16(repY)) <= 3 && wait >= 96 {
                beginKillRepton(audio)
                return true
            }
            if wait < 96 {
                let (w, o) = wait.addingReportingOverflow(3)
                screens[currentScreen].monsters[i].waitCounter = o ? 255 : w
                if wait < 64, w >= 64 { feelHatch(Int(mx >> 2), Int(my >> 2)) }
                drawPlayingSpriteWorld(mx, my, wait < 64 ? 0x09 : 0x0F)
                continue
            }
            if mx & 3 == 0 && my & 3 == 0 {
                let (dx, dy) = chooseMonsterDir(Int(mx >> 2), Int(my >> 2))
                screens[currentScreen].monsters[i].dx = dx
                screens[currentScreen].monsters[i].dy = dy
            }
            drawWorldObject(Int(mx >> 2), Int(my >> 2))
            let dx = screens[currentScreen].monsters[i].dx, dy = screens[currentScreen].monsters[i].dy
            let nx = UInt8(min(max(Int16(mx) + Int16(dx), 0), 124))
            let ny = UInt8(min(max(Int16(my) + Int16(dy), 0), 124))
            screens[currentScreen].monsters[i].xpos = nx
            screens[currentScreen].monsters[i].ypos = ny
            if getObj(Int(nx >> 2), Int(ny >> 2)) == R2Obj.rock {
                screens[currentScreen].monsters[i].active = false
                addScore(500)
                recomputeGlobalCounters()
                updateGuardianSkulls()
                continue
            }
            drawPlayingSpriteWorld(nx, ny, mSp)
        }
        return false
    }

    private func chooseMonsterDir(_ mx: Int, _ my: Int) -> (Int8, Int8) {
        let (rx, ry) = reptonMapPos()
        var bestDist = (mx - rx) * (mx - rx) + (my - ry) * (my - ry)
        var best: (Int8, Int8) = (0, 0)
        for (dx, dy) in [(0, -1), (0, 1), (1, 0), (-1, 0)] {
            let nx = mx + dx, ny = my + dy
            if nx >= 0 && nx < 32 && ny >= 0 && ny < 32 && R2Obj.isPassableBySpirit(getObj(nx, ny)) {
                let d = (nx - rx) * (nx - rx) + (ny - ry) * (ny - ry)
                if d < bestDist {
                    bestDist = d
                    best = (Int8(dx), Int8(dy))
                }
            }
        }
        return best
    }

    private func updateSpirits(_ audio: SoundSink) -> Bool {
        let repX = viewX &+ 15, repY = viewY &+ 15
        let count = screens[currentScreen].spirits.count
        for i in 0 ..< count {
            if !screens[currentScreen].spirits[i].active { continue }
            let sx = screens[currentScreen].spirits[i].xpos
            let sy = screens[currentScreen].spirits[i].ypos

            if abs(Int16(sx) - Int16(repX)) <= 3 && abs(Int16(sy) - Int16(repY)) <= 3 {
                beginKillRepton(audio)
                return true
            }

            if sx & 3 == 0 && sy & 3 == 0 {
                let gx = Int(sx >> 2), gy = Int(sy >> 2)
                if getObj(gx, gy) == R2Obj.cage {
                    setObj(gx, gy, R2Obj.diamond)
                    screens[currentScreen].spirits[i].active = false
                    addScore(500)
                    if soundOn { audio.sound(0x13, 1, 210, 2) }
                    drawWorldObject(gx, gy)
                    continue
                }
                let dir = screens[currentScreen].spirits[i].dir
                if let next = r2ChooseSpiritStep(screens[currentScreen].tiles, gx, gy, dir) {
                    let (dx, dy) = next.delta
                    screens[currentScreen].spirits[i].dir = next
                    screens[currentScreen].spirits[i].dx = dx
                    screens[currentScreen].spirits[i].dy = dy
                } else {
                    screens[currentScreen].spirits[i].dx = 0
                    screens[currentScreen].spirits[i].dy = 0
                }
            }

            let ox0 = Int(sx >> 2), oy0 = Int(sy >> 2)
            drawWorldObject(ox0, oy0)
            if sx & 3 != 0 && ox0 + 1 < 32 { drawWorldObject(ox0 + 1, oy0) }
            if sy & 3 != 0 && oy0 + 1 < 32 { drawWorldObject(ox0, oy0 + 1) }

            let dx = screens[currentScreen].spirits[i].dx, dy = screens[currentScreen].spirits[i].dy
            let nx = UInt8(min(max(Int16(sx) + Int16(dx), 0), 124))
            let ny = UInt8(min(max(Int16(sy) + Int16(dy), 0), 124))
            screens[currentScreen].spirits[i].xpos = nx
            screens[currentScreen].spirits[i].ypos = ny
            if nx & 3 == 0 && ny & 3 == 0 {
                screens[currentScreen].spirits[i].frame &+= 1
                let gx = Int(nx >> 2), gy = Int(ny >> 2)
                if getObj(gx, gy) == R2Obj.cage {
                    setObj(gx, gy, R2Obj.diamond)
                    screens[currentScreen].spirits[i].active = false
                    addScore(500)
                    if soundOn { audio.sound(0x13, 1, 210, 2) }
                    drawWorldObject(gx, gy)
                    continue
                }
            }
            let frame = Int(screens[currentScreen].spirits[i].frame & 3)
            drawPlayingSpriteWorld(nx &+ 1, ny &+ 1, 0x0A + frame)
        }
        return false
    }

    /// The meteor shower over screen A (rows 0...15).
    private func updateMeteors(_ audio: SoundSink) -> Bool {
        let repX = viewX &+ 15, repY = viewY &+ 15
        if mainLoopCounter & 0x0F == 0 {
            if let slot = meteors.firstIndex(where: { !$0.active }) {
                let col = (nextRand() % 28 + 2) &* 4
                meteors[slot] = R2Meteor(active: true, xpos: col, ypos: 0)
            }
        }
        for i in meteors.indices {
            if !meteors[i].active { continue }
            let mx = meteors[i].xpos, my = meteors[i].ypos
            drawWorldObject(Int(mx >> 2), Int(my >> 2))
            let ny = my == 255 ? 255 : my + 1
            let gy = Int(ny >> 2), gx = Int(mx >> 2)
            if gy >= 15 || !R2Obj.isEmpty(getObj(gx, gy)) {
                meteors[i].active = false
                continue
            }
            meteors[i].ypos = ny
            drawPlayingSpriteWorld(mx &+ 1, ny, 0x0E)
            if abs(Int16(mx) - Int16(repX)) <= 2 && abs(Int16(ny) - Int16(repY)) <= 2 {
                beginKillRepton(audio)
                return true
            }
        }
        return false
    }

    // MARK: - BBC MODE 5 drawing

    @inline(__always) private func worldToScreen(_ tx: UInt8, _ ty: UInt8) -> (Int, Int) {
        (Int(Int8(bitPattern: tx &- viewX)), Int(Int8(bitPattern: ty &- viewY)))
    }

    private func drawScreenCell(_ col: Int, _ row: Int, _ tx: UInt8, _ ty: UInt8) {
        let obj = tx >= 128 || ty >= 128 ? R2Obj.wallFirst : getObj(Int(tx >> 2), Int(ty >> 2))
        screen.drawRawCell(col, row, r2LookupSubtileBytes(obj, Int(tx & 3), Int(ty & 3)))
    }

    private func drawWorldObject(_ ox: Int, _ oy: Int) {
        let tx0 = UInt8(truncatingIfNeeded: ox * 4), ty0 = UInt8(truncatingIfNeeded: oy * 4)
        for dy in 0 ..< UInt8(4) {
            for dx in 0 ..< UInt8(4) {
                let tx = tx0 &+ dx, ty = ty0 &+ dy
                let (sx, sy) = worldToScreen(tx, ty)
                if sx >= 0 && sx < 32 && sy >= 0 && sy < 32 { drawScreenCell(sx, sy, tx, ty) }
            }
        }
    }

    private func drawPlayingSpriteAt(_ sx: Int, _ sy: Int, _ idx: Int) {
        let size = R2_PLAYING_SPRITES[min(idx, R2_PLAYING_SPRITES.count - 1)].1
        for py in 0 ..< size {
            let cy = sy + py
            if cy < 0 || cy >= 32 { continue }
            for px in 0 ..< size {
                let cx = sx + px
                if cx < 0 || cx >= 32 { continue }
                screen.drawRawCell(cx, cy, r2PlayingSpriteCell(idx, px, py))
            }
        }
    }

    private func drawPlayingSpriteWorld(_ tx: UInt8, _ ty: UInt8, _ idx: Int) {
        let (sx, sy) = worldToScreen(tx, ty)
        drawPlayingSpriteAt(sx, sy, idx)
    }

    private func drawRepton() {
        let size = R2_PLAYING_SPRITES[min(reptonSprite, 30)].1
        let off = size == 2 ? 15 : 14
        drawPlayingSpriteAt(off, off, reptonSprite)
    }

    public func redrawViewport() {
        for row in 0 ..< 32 {
            let ty = viewY &+ UInt8(row)
            for col in 0 ..< 32 { drawScreenCell(col, row, viewX &+ UInt8(col), ty) }
        }
        for s in screens[currentScreen].spirits where s.active {
            drawPlayingSpriteWorld(s.xpos &+ 1, s.ypos &+ 1, 0x0A + Int(s.frame & 3))
        }
        for m in screens[currentScreen].monsters where m.active {
            drawPlayingSpriteWorld(m.xpos, m.ypos, m.waitCounter < 64 ? 0x09 : 0x10)
        }
        drawRepton()
    }

    private func drawBrickTitle() {
        screen.drawReptonLogoShifted(1, 1)
        // The yellow "2" in columns 30 and 31.
        screen.drawRawCell(30, 1, [0x70, 0x70, 0x70, 0x70, 0x00, 0x00, 0x00, 0x00])
        screen.drawRawCell(31, 1, [0xE0, 0xF0, 0xF0, 0xF0, 0x30, 0x30, 0x30, 0x30])
        screen.drawRawCell(30, 2, [UInt8](repeating: 0x00, count: 8))
        screen.drawRawCell(31, 2, [UInt8](repeating: 0x30, count: 8))
        screen.drawRawCell(30, 3, [0x00, 0x00, 0x70, 0x70, 0x70, 0x70, 0x60, 0x60])
        screen.drawRawCell(31, 3, [0x30, 0x30, 0xF0, 0xF0, 0xF0, 0xE0, 0x00, 0x00])
        screen.drawRawCell(30, 4, [UInt8](repeating: 0x60, count: 8))
        screen.drawRawCell(31, 4, [UInt8](repeating: 0x00, count: 8))
        screen.drawRawCell(30, 5, [0x60, 0x60, 0x60, 0x60, 0x70, 0x70, 0x70, 0x70])
        screen.drawRawCell(31, 5, [0x00, 0x00, 0x00, 0x00, 0xF0, 0xF0, 0xF0, 0xF0])
    }

    public func renderStatusScreen() {
        recomputeGlobalCounters()
        screen.clear()
        screen.resetDefaultPalette()
        if blockTitle {
            screen.drawBlockTitle("REPTON 2", 2, rows: [1, 1, 1, 2, 2, 2, 3, 3])
        } else {
            drawBrickTitle()
        }

        screen.colourMask = 0xF0
        screen.writeStr(5, 8, "REPTON 2 - WORLD QUEST")

        screen.colourMask = 0xFF
        screen.writeStr(4, 10, "Score      : \(score)")
        screen.writeStr(4, 12, "Lives      : \(max(lives &+ 1, 0))")
        screen.writeStr(4, 14, "Screen     : \(currentScreenLetter) (of 16)")

        screen.colourMask = 0xF0
        screen.writeStr(4, 17, "REMAINING ACROSS WORLD:")
        screen.colourMask = 0x0F
        screen.writeStr(4, 19, "Diamonds     : \(counters.diamonds)")
        screen.writeStr(4, 21, "Earth        : \(counters.earth)")
        screen.writeStr(4, 23, "Monsters     : \(counters.monsters)")
        screen.writeStr(4, 25, "Puzzle Pieces: \(counters.puzzlePieces)")
        screen.writeStr(4, 27, "Transporters : \(counters.transporters)")

        screen.colourMask = 0xFF
        if saveFlash > 0 {
            screen.writeStr(7, 29, "World Saved to Disk!")
        } else {
            screen.writeStr(2, 29, "SPACE:Play  M:Map  F4:Save")
        }
        screen.colourMask = 0x0F
        screen.writeStr(2, 31, "ESC:Kill   R:New World")
    }

    public func renderMinimap(_ screenIdx: Int) {
        screen.clear()
        screen.setMinimapPalette()
        let tiles = screens[screenIdx].tiles
        func isWallAt(_ x: Int, _ y: Int) -> Bool {
            if x < 0 || x >= 32 || y < 0 || y >= 32 { return true }
            return R2Obj.isWall(tiles[y * 32 + x])
        }
        let iconTransporter: [UInt8] = [0x66, 0x99, 0xF0, 0xFF, 0xFF, 0xF0, 0x99, 0x66]
        let iconSkull: [UInt8] = [0x60, 0xF0, 0x90, 0xF0, 0x60, 0x60, 0x50, 0x00]
        let iconCage: [UInt8] = [0xF0, 0x99, 0x99, 0xF0, 0x99, 0x99, 0xF0, 0x00]
        let iconPuzzle: [UInt8] = [0x60, 0xF0, 0xF0, 0x66, 0x66, 0xF0, 0xF0, 0x00]
        let iconFinish: [UInt8] = [0x66, 0xFF, 0xFF, 0xF0, 0xF0, 0xFF, 0xFF, 0x66]
        let iconStatus: [UInt8] = [0x66, 0x90, 0x80, 0x66, 0x10, 0x90, 0x66, 0x00]

        for y in 0 ..< 32 {
            for x in 0 ..< 32 {
                let obj = tiles[y * 32 + x]
                if R2Obj.isEmpty(obj) { continue }
                if R2Obj.isWall(obj) {
                    var cell: [UInt8] = [0x00, 0x0D, 0x0D, 0x00, 0x07, 0x07, 0x07, 0x00]
                    if !isWallAt(x, y - 1) { cell[0] = 0xF0 }
                    if !isWallAt(x, y + 1) { cell[7] = 0xF0 }
                    if !isWallAt(x - 1, y) { for i in 0 ..< 8 { cell[i] = (cell[i] & 0x77) | 0x80 } }
                    if !isWallAt(x + 1, y) { for i in 0 ..< 8 { cell[i] = (cell[i] & 0xEE) | 0x10 } }
                    screen.drawRawCell(x, y, cell)
                    continue
                }
                switch obj {
                case R2Obj.earth1: screen.drawTile(x, y, 0x24)
                case R2Obj.earth2, R2Obj.earth3: screen.drawTile(x, y, 0x25)
                case R2Obj.diamond: screen.drawTile(x, y, 0xC3)
                case R2Obj.safe: screen.drawTile(x, y, 0xBD)
                case R2Obj.key: screen.drawTile(x, y, 0xBE)
                case R2Obj.egg: screen.drawTile(x, y, 0xBF)
                case R2Obj.rock: screen.drawTile(x, y, 0xC0)
                case R2Obj.transporter: screen.drawRawCell(x, y, iconTransporter)
                case R2Obj.skull: screen.drawRawCell(x, y, iconSkull)
                case R2Obj.cage: screen.drawRawCell(x, y, iconCage)
                case R2Obj.spiritOrFinish: screen.drawRawCell(x, y, iconFinish)
                case R2Obj.statusTrigger: screen.drawRawCell(x, y, iconStatus)
                default: if R2Obj.isPuzzle(obj) { screen.drawRawCell(x, y, iconPuzzle) }
                }
            }
        }
        if screenIdx == currentScreen {
            let (rx, ry) = reptonMapPos()
            screen.drawMinimapMarker(rx, ry, true)
        }
    }

    private func renderCompletedScreen() {
        screen.clear()
        screen.resetDefaultPalette()
        screen.drawFinishedBanner()
        screen.colourMask = 0xF0
        screen.writeStr(3, 15, "REPTON 2 IS ENDED!")
        screen.colourMask = 0xFF
        screen.writeStr(3, 18, "Final Score : \(score)")
        screen.colourMask = 0x0F
        screen.writeStr(6, 26, "Press SPACE for New World")
    }

    // MARK: - Saving the whole world

    public func serializeWorld() -> [UInt8] {
        var out: [UInt8] = Array("R2W1".utf8)
        out.reserveCapacity(17_000)
        out.append(UInt8(truncatingIfNeeded: currentScreen))
        out.append(UInt8(truncatingIfNeeded: respawnScreen))
        out.append(UInt8(truncatingIfNeeded: respawnX))
        out.append(UInt8(truncatingIfNeeded: respawnY))
        out.append(viewX)
        out.append(viewY)
        func le32(_ v: UInt32) { for k in 0 ..< 4 { out.append(UInt8(truncatingIfNeeded: v >> (8 * UInt32(k)))) } }
        le32(score)
        le32(hiScore)
        le32(UInt32(bitPattern: lives))
        for t in transporters { out.append(t.used ? 1 : 0) }
        for p in puzzlePieces { out.append(p.collected ? 1 : 0) }
        for s in screens {
            out.append(s.visited ? 1 : 0)
            out += s.tiles
        }
        return out
    }

    @discardableResult
    public func deserializeWorld(_ b: [UInt8]) -> Bool {
        let expected = 4 + 6 + 12 + R2_NUM_TRANSPORTERS + R2_NUM_PUZZLE_PIECES + R2_NUM_SCREENS * 1025
        if b.count != expected || !b[0 ..< 4].elementsEqual(Array("R2W1".utf8)) { return false }
        var p = 4
        currentScreen = min(Int(b[p]), R2_NUM_SCREENS - 1)
        respawnScreen = min(Int(b[p + 1]), R2_NUM_SCREENS - 1)
        respawnX = min(Int(b[p + 2]), 31)
        respawnY = min(Int(b[p + 3]), 31)
        viewX = b[p + 4]
        viewY = b[p + 5]
        p += 6
        func le32(_ i: Int) -> UInt32 {
            UInt32(b[i]) | UInt32(b[i + 1]) << 8 | UInt32(b[i + 2]) << 16 | UInt32(b[i + 3]) << 24
        }
        score = le32(p)
        hiScore = le32(p + 4)
        lives = Int32(bitPattern: le32(p + 8))
        p += 12
        for i in transporters.indices {
            transporters[i].used = b[p] != 0
            p += 1
        }
        for i in puzzlePieces.indices {
            puzzlePieces[i].collected = b[p] != 0
            p += 1
        }
        for i in screens.indices {
            screens[i].visited = b[p] != 0
            p += 1
            screens[i].tiles = Array(b[p ..< p + 1024])
            p += 1024
        }
        recomputeGlobalCounters()
        updateGuardianSkulls()
        return true
    }

    private static var savePath: URL? { SaveLocation.reptonTwo?.appendingPathComponent("savegame.bin") }

    /// Write savegame.tmp, then rename it over savegame.bin. True when it worked.
    public func saveWorldToDisk() -> Bool {
        guard let path = Self.savePath else { return false }
        let fm = FileManager.default
        do {
            try fm.createDirectory(at: path.deletingLastPathComponent(), withIntermediateDirectories: true)
            let tmp = path.deletingPathExtension().appendingPathExtension("tmp")
            try Data(serializeWorld()).write(to: tmp)
            return rename(tmp.path, path.path) == 0
        } catch {
            return false
        }
    }

    @discardableResult
    public func loadWorldFromDisk() -> Bool {
        guard let path = Self.savePath, let d = try? Data(contentsOf: path) else { return false }
        return deserializeWorld([UInt8](d))
    }
}

private func r2SpiritCanEnter(_ tiles: [UInt8], _ x: Int, _ y: Int) -> Bool {
    if x < 0 || x >= 32 || y < 0 || y >= 32 { return false }
    let o = tiles[y * 32 + x]
    return R2Obj.isPassableBySpirit(o) || o == R2Obj.cage
}

private func r2InitialSpiritDir(_ t: [UInt8], _ x: Int, _ y: Int) -> R2SpiritDir {
    if !r2SpiritCanEnter(t, x - 1, y) && r2SpiritCanEnter(t, x, y - 1) { return .north }
    if !r2SpiritCanEnter(t, x, y + 1) && r2SpiritCanEnter(t, x - 1, y) { return .west }
    if !r2SpiritCanEnter(t, x, y - 1) && r2SpiritCanEnter(t, x + 1, y) { return .east }
    if !r2SpiritCanEnter(t, x + 1, y) && r2SpiritCanEnter(t, x, y + 1) { return .south }
    return .north
}

private func r2ChooseSpiritStep(_ t: [UInt8], _ x: Int, _ y: Int, _ dir: R2SpiritDir) -> R2SpiritDir? {
    for cand in [dir.left, dir, dir.right, dir.right.right] {
        let (dx, dy) = cand.delta
        if r2SpiritCanEnter(t, x + Int(dx), y + Int(dy)) { return cand }
    }
    return nil
}
