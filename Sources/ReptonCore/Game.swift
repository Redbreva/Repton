// Repton: all 12 screens (A-L) from the 5-bit packed maps, the 4-step scrolling, rocks and eggs
// that fall and roll, monsters that hatch and chase, keys and safes, the 6000 timer with its
// warning flash, the death explosion, dissolves, the map (A-H), passwords and level select, the
// high score entry and table, the finished screen, and the music. The Repton 3 packs run through
// GameR3.swift. From src/game.rs (v1.0).

import Foundation

let OBJ_TL_ROUND_BRICK: UInt8 = 0x00
let OBJ_TR_ROUND_BRICK: UInt8 = 0x01
let OBJ_TL_ROUND_SOLID: UInt8 = 0x09
let OBJ_TR_ROUND_SOLID: UInt8 = 0x0A
let OBJ_HORIZ_OVALS: UInt8 = 0x15
let OBJ_OFFSCREEN_SOLID: UInt8 = 0x16
let OBJ_SAFE: UInt8 = 0x17
let OBJ_EARTH_1: UInt8 = 0x18
let OBJ_EARTH_3: UInt8 = 0x1A
let OBJ_KEY: UInt8 = 0x1B
let OBJ_EGG: UInt8 = 0x1C
let OBJ_ROCK: UInt8 = 0x1D
let OBJ_DIAMOND: UInt8 = 0x1E
let OBJ_EMPTY: UInt8 = 0x1F
let OBJ_REPTON_MARKER: UInt8 = 0xFF
let OFFSCREEN_TILE: UInt8 = 0x15

public struct InputState: Equatable {
    public var up = false, down = false, left = false, right = false
    public var spacePressed = false, returnPressed = false, escapePressed = false, mapPressed = false
    public var passwordPressed = false, restartPressed = false
    public var soundOnPressed = false, soundOffPressed = false, musicOnPressed = false, musicOffPressed = false
    public init() {}
}

struct Monster {
    var active = false
    var xpos: UInt8 = 0
    var ypos: UInt8 = 0
    var dx: Int8 = 0
    var dy: Int8 = 0
    var waitCounter: UInt8 = 0
}

struct HighScoreEntry {
    var score: UInt32
    var name: String
}

public enum DissolveTarget: Equatable { case status, miniMap, levelDraw, highScoreEntry }

public enum GameMode: Equatable {
    case status
    case introMusic(noteIdx: Int, waitVsyncs: UInt8)
    case dissolve(passesLeft: UInt8, target: DissolveTarget)
    case levelDraw(row: Int)
    case playing
    case outOfTime(waitVsyncs: UInt8)
    case dying(step: UInt8, waitVsyncs: UInt8)
    case miniMap
    case passwordEntry
    case highScoreEntry
    case highScoreTable
    case completed
}

private let PLUS_TOP: [UInt8] = [0x00, 0x00, 0x00, 0x00, 0x10, 0x10, 0x10, 0x10]
private let PLUS_TOP_R: [UInt8] = [0x00, 0x00, 0x00, 0x00, 0x80, 0x80, 0x80, 0x80]
private let PLUS_MID_L: [UInt8] = [0x10, 0x10, 0x70, 0x70, 0x70, 0x70, 0x10, 0x10]
private let PLUS_MID_R: [UInt8] = [0x80, 0x80, 0xE0, 0xE0, 0xE0, 0xE0, 0x80, 0x80]
private let PLUS_BOT: [UInt8] = [0x10, 0x10, 0x10, 0x10, 0x00, 0x00, 0x00, 0x00]
private let PLUS_BOT_R: [UInt8] = [0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x00, 0x00]

/// The first `n` Unicode scalars of `s` (Rust's `chars().take(n)`).
func prefixScalars(_ s: String, _ n: Int) -> String {
    var v = String.UnicodeScalarView()
    v.append(contentsOf: s.unicodeScalars.prefix(n))
    return String(v)
}

/// `format!("{:<22}", s)`, then the first 22 bytes (the text is ASCII).
func padTo22(_ s: String) -> String {
    let b = Array(s.utf8)
    let padded = b + [UInt8](repeating: 0x20, count: max(0, 22 - b.count))
    return String(decoding: padded.prefix(22), as: UTF8.self)
}

func eqIgnoreASCIICase(_ a: String, _ b: String) -> Bool {
    let x = Array(a.utf8), y = Array(b.utf8)
    if x.count != y.count { return false }
    for i in 0 ..< x.count {
        let p = (65 ... 90).contains(x[i]) ? x[i] + 32 : x[i]
        let q = (65 ... 90).contains(y[i]) ? y[i] + 32 : y[i]
        if p != q { return false }
    }
    return true
}

public final class ReptonGame {
    public var screen = BbcScreen()
    /// The app's title, in the block letters the other games use. Without it the screens have v1.0's brick one, which
    /// is what the traces are compared with.
    let blockTitle: Bool
    public var mode: GameMode = .status
    /// For the controller's rumble: see Jolt.swift
    var jolt: Jolt?

    public var level = 0
    public var startedOnLevel = 0
    public var lives: Int32 = 3
    public var score: UInt32 = 0
    public var hiScore: UInt32 = 0
    public var timeLeft: UInt32 = 6000
    public var diamondsLeft: UInt32 = 0

    public var soundOn = true
    public var musicOn = true

    var map = [UInt8](repeating: OBJ_EMPTY, count: 1024)

    public var packs: [GamePack]
    public var packIdx = 0
    public var browsingPackIdx = 0
    public var hoveredCollectionTab: PackCollection?
    public var hoveredPackTab: Int?
    var r3 = R3State()

    var viewX: UInt8 = 2
    var viewY: UInt8 = 2

    var vertDir: Int8 = 0
    /// The way he last walked up (1) or down (-1) the screen; only the Hi-Res picture looks at it
    var lastVertDir: Int8 = -1
    var horizDir: Int8 = 0
    var reptonPose = 10
    var idleCounter: UInt8 = 0
    var mainLoopCounter: UInt8 = 0
    var tickDivider: UInt8 = 0

    var monsters = [Monster](repeating: Monster(), count: 4)

    var musicRateCycle: UInt8 = 0xFF
    var musicNoteIdx: UInt8 = 0xFF
    var musicEnabled = false
    var mapReturnToPlay = false

    public var progress: ProgressData
    public var selectedLevel: Int
    public var hoveredPasswordRow: Int?
    public var passwordError = false
    var levelsReturnToPlay = false
    var navPrevUp = false, navPrevDown = false, navPrevLeft = false, navPrevRight = false

    public var textBuf = ""

    var highScores: [HighScoreEntry]
    var restartHidesHs = true

    var rng: UInt32 = 0x1985_BEEB

    public init(blockTitle: Bool = false) {
        self.blockTitle = blockTitle
        progress = ProgressData.load()
        highScores = progress.highScores.map { HighScoreEntry(score: $0.0, name: $0.1) }
        hiScore = highScores.first?.score ?? 8000
        selectedLevel = progress.firstUncompletedUnlocked()
        packs = loadAllPacks()
        loadLevel(0)
        resetLifeState()
        renderStatusScreen()
    }

    public var currentPackId: String { packs[packIdx].id }
    public var currentPackName: String { packs[packIdx].name }
    public var currentNumLevels: Int { packs[packIdx].numLevels }
    public var browsingPack: GamePack { packs[browsingPackIdx] }

    public func passwordForPack(_ pIdx: Int, _ lvl: Int) -> String {
        if pIdx < packs.count, case let .repton3(p) = packs[pIdx] {
            return lvl < p.levels.count ? p.levels[lvl].password : "--------"
        }
        return PASSWORDS[lvl % 12]
    }

    public func currentPassword(_ lvl: Int) -> String { passwordForPack(packIdx, lvl) }

    public func currentWallColour() -> UInt8 {
        if packIdx < packs.count, case let .repton3(p) = packs[packIdx] {
            return level < p.levels.count ? p.levels[level].palette[1] : 1
        }
        return SCREEN_COLOURS[level % 12]
    }

    public var isTextEntry: Bool { mode == .passwordEntry || mode == .highScoreEntry }

    public var isNewGameUnstarted: Bool {
        let initial = isRepton3 ? r3.timeLimit : 6000
        return lives == 3 && score == 0 && timeLeft == initial
    }

    public var mapObjects: [UInt8] { map }
    public var viewPos: (UInt8, UInt8) { (viewX, viewY) }

    public func reptonMapPos() -> (Int, Int) {
        let ox = Int((viewX &+ 15) >> 2), oy = Int((viewY &+ 15) >> 2)
        return (min(ox, 31), min(oy, 31))
    }

    public var reptonPoseValue: Int { reptonPose }
    public var mainLoopCounterValue: UInt8 { mainLoopCounter }

    public func activeMonsters() -> [(UInt8, UInt8, UInt8)] {
        if isRepton3 {
            return r3.monsters.filter { $0.active }.map { ($0.xpos, $0.ypos, $0.waitCounter) }
        }
        return monsters.filter { $0.active }.map { ($0.xpos, $0.ypos, $0.waitCounter) }
    }

    public func highScoresList() -> [(UInt32, String)] { highScores.map { ($0.score, $0.name) } }

    public var isFlashingWhite: Bool { screen.palette[0] == 7 }

    public func stripState(controllerConnected: Bool, useController: Bool, padStyle: PadStyle,
                           fullscreen: Bool, hires: Bool) -> StripState {
        var st = StripState()
        st.soundOn = soundOn
        st.musicOn = musicOn
        st.inGame = mode == .playing
        st.onStatus = mode == .status
        st.canPassword = mode == .status || mode == .playing
        st.onPassword = mode == .passwordEntry
        st.canMap = isRepton3 || level < 8
        st.onMap = mode == .miniMap
        st.controllerConnected = controllerConnected
        st.useController = useController
        st.padStyle = padStyle
        st.fullscreen = fullscreen
        st.hires = hires
        return st
    }

    public func handleStripAction(_ action: StripAction, _ audio: SoundSink) {
        if mode == .highScoreEntry { return }
        if mode == .passwordEntry {
            if action == .password { closePasswordScreen() }
            return
        }
        switch action {
        case .playSpace:
            switch mode {
            case .status: startOrResumeFromStatus(audio)
            case .miniMap: closeMinimap()
            case .highScoreTable: startFreshGame(false)
            case .completed:
                level = 0
                loadLevel(0)
                resetLifeState()
                renderStatusScreen()
                mode = .status
            default: break
            }
        case .statusReturn:
            if mode == .playing {
                musicEnabled = false
                audio.flushAll()
                beginDissolve(.status)
            }
        case .showMap:
            if isRepton3 || level < 8 {
                switch mode {
                case .status:
                    mapReturnToPlay = false
                    musicEnabled = false
                    audio.flushAll()
                    beginDissolve(.miniMap)
                case .playing:
                    mapReturnToPlay = true
                    musicEnabled = false
                    audio.flushAll()
                    beginDissolve(.miniMap)
                case .miniMap: closeMinimap()
                default: break
                }
            }
        case .password:
            switch mode {
            case .status: openPasswordScreen(false, audio)
            case .playing: openPasswordScreen(true, audio)
            default: break
            }
        case .toggleSound:
            soundOn.toggle()
            if !soundOn { audio.flushAll() }
            if mode == .status { updateStatusSoundMusic() }
        case .toggleMusic:
            musicOn.toggle()
            if !musicOn { audio.flushAll() }
            if mode == .status { updateStatusSoundMusic() }
        case .killRepton:
            if mode == .playing { beginKillRepton(audio) }
        case .restart:
            musicEnabled = false
            audio.flushAll()
            restartGame()
        case .toggleController, .toggleFullscreen, .toggleHiRes, .unused:
            break
        }
    }

    public func pushTextChar(_ ch: UnicodeScalar) {
        if !isTextEntry { return }
        let b = ch.value
        let allowed = (0x20 ... 0x3A).contains(b) || (0x41 ... 0x5A).contains(b) || (0x61 ... 0x7A).contains(b)
        if allowed && textBuf.utf8.count < 22 {
            textBuf.unicodeScalars.append(ch)
            passwordError = false
            redrawTextInput()
        }
    }

    public func backspaceText() {
        if !isTextEntry { return }
        if !textBuf.isEmpty {
            textBuf.unicodeScalars.removeLast()
            passwordError = false
            redrawTextInput()
        }
    }

    public func submitText(_ audio: SoundSink) {
        switch mode {
        case .passwordEntry:
            let entered = String(rustTrim(textBuf))
            if entered.isEmpty {
                launchLevel(browsingPackIdx, selectedLevel, audio)
                return
            }
            var matched: (Int, Int)?
            let order = [browsingPackIdx] + (0 ..< packs.count).filter { $0 != browsingPackIdx }
            outer: for pidx in order {
                for lvl in 0 ..< packs[pidx].numLevels where eqIgnoreASCIICase(entered, passwordForPack(pidx, lvl)) {
                    matched = (pidx, lvl)
                    break outer
                }
            }
            if let (pidx, lvl) = matched {
                let pid = packs[pidx].id
                let n = packs[pidx].numLevels
                if progress.markUnlockedIn(pid, lvl, n) { progress.save() }
                passwordError = false
                launchLevel(pidx, lvl, audio)
            } else {
                passwordError = true
                renderPasswordScreen()
            }
        case .highScoreEntry:
            let name = rustTrim(textBuf).isEmpty ? "Repton Player" : textBuf
            // Replace the first lowest score (Rust's min_by_key keeps the first), then sort stably.
            if !highScores.isEmpty {
                var minIdx = 0
                for i in 1 ..< highScores.count where highScores[i].score < highScores[minIdx].score { minIdx = i }
                highScores[minIdx] = HighScoreEntry(score: score, name: name)
            }
            highScores = highScores.enumerated().sorted { a, b in
                a.element.score != b.element.score ? a.element.score > b.element.score : a.offset < b.offset
            }.map { $0.element }
            progress.highScores = highScores.map { ($0.score, $0.name) }
            progress.save()
            renderHighScoreTable()
            mode = .highScoreTable
        default:
            break
        }
    }

    private func redrawTextInput() {
        switch mode {
        case .passwordEntry: renderPasswordScreen()
        case .highScoreEntry:
            screen.colourMask = 0xF0
            screen.writeStr(3, 22, padTo22(textBuf))
        default: break
        }
    }

    private func playChord(_ n1: UInt8, _ n2: UInt8, _ n3: UInt8, _ audio: SoundSink) {
        if n1 != 0 { audio.sound(0x11, 1, n1, 1) }
        if n2 != 0 { audio.sound(0x12, 1, n2, 1) }
        if n3 != 0 { audio.sound(0x13, 1, n3, 1) }
    }

    /// One 50 Hz BBC Micro VSYNC (20 ms).
    public func tickVsync(_ input: InputState, _ audio: SoundSink) {
        if musicEnabled && mode == .playing {
            musicRateCycle &+= 1
            if musicRateCycle & 0x07 == 0 {
                musicNoteIdx &+= 1
                if soundOn && musicOn {
                    let i = Int(musicNoteIdx)
                    playChord(MAIN_MUSIC_CH1[i], MAIN_MUSIC_CH2[i], MAIN_MUSIC_CH3[i], audio)
                }
            }
        }

        if !isTextEntry {
            if input.soundOffPressed {
                soundOn = false
                audio.flushAll()
                if mode == .status { updateStatusSoundMusic() }
            }
            if input.soundOnPressed {
                soundOn = true
                if mode == .status { updateStatusSoundMusic() }
            }
            if input.musicOffPressed {
                musicOn = false
                audio.flushAll()
                if mode == .status { updateStatusSoundMusic() }
            }
            if input.musicOnPressed {
                musicOn = true
                if mode == .status { updateStatusSoundMusic() }
            }
            if input.restartPressed
                && [GameMode.status, .playing, .miniMap, .highScoreTable, .completed].contains(mode) {
                musicEnabled = false
                audio.flushAll()
                restartGame()
                return
            }
        }

        switch mode {
        case .status:
            if input.passwordPressed {
                openPasswordScreen(false, audio)
            } else if input.mapPressed && (isRepton3 || level < 8) {
                mapReturnToPlay = false
                beginDissolve(.miniMap)
            } else if input.spacePressed {
                startOrResumeFromStatus(audio)
            }

        case let .introMusic(noteIdx, waitVsyncs):
            if waitVsyncs > 0 {
                mode = .introMusic(noteIdx: noteIdx, waitVsyncs: waitVsyncs - 1)
            } else if noteIdx < 52 {
                if soundOn {
                    playChord(INTRO_MUSIC_CH1[noteIdx], INTRO_MUSIC_CH2[noteIdx], INTRO_MUSIC_CH3[noteIdx], audio)
                }
                mode = .introMusic(noteIdx: noteIdx + 1, waitVsyncs: 3)
            } else {
                beginDissolve(.levelDraw)
            }

        case let .dissolve(passesLeft, target):
            if passesLeft > 0 {
                screen.dissolvePass(&rng)
                mode = .dissolve(passesLeft: passesLeft - 1, target: target)
            } else {
                screen.clear()
                switch target {
                case .status:
                    renderStatusScreen()
                    mode = .status
                case .miniMap:
                    renderMinimap()
                    mode = .miniMap
                case .levelDraw:
                    if isRepton3 { applyR3LevelPalette() } else { screen.setLevelPalette(SCREEN_COLOURS[level % 12]) }
                    mode = .levelDraw(row: 0)
                case .highScoreEntry:
                    renderHighScoreEntry()
                    mode = .highScoreEntry
                }
            }

        case let .levelDraw(row):
            if row < 32 {
                let tileY = viewY &+ UInt8(row)
                if isRepton3 {
                    for col in 0 ..< 32 { drawR3ScreenCell(col, row, viewX &+ UInt8(col), tileY) }
                } else {
                    for col in 0 ..< 32 { screen.drawTile(col, row, lookupTile(viewX &+ UInt8(col), tileY)) }
                }
                mode = .levelDraw(row: row + 1)
            } else {
                if isRepton3 {
                    drawR3AllEntities()
                    drawR3Repton()
                } else {
                    drawAllMonsters()
                    drawRepton()
                }
                musicNoteIdx = 0xFF
                musicRateCycle = 0xFF
                musicEnabled = true
                tickDivider = 0
                mode = .playing
            }

        case .playing:
            if input.returnPressed {
                musicEnabled = false
                audio.flushAll()
                beginDissolve(.status)
                return
            }
            if input.mapPressed && (isRepton3 || level < 8) {
                mapReturnToPlay = true
                musicEnabled = false
                audio.flushAll()
                beginDissolve(.miniMap)
                return
            }
            if input.passwordPressed {
                openPasswordScreen(true, audio)
                return
            }
            if input.escapePressed {
                beginKillRepton(audio)
                return
            }
            tickDivider ^= 1
            if tickDivider == 0 {
                if isRepton3 { stepR3Gameplay(input, audio) } else { stepGameplay(input, audio) }
            }

        case let .outOfTime(waitVsyncs):
            if waitVsyncs > 1 {
                mode = .outOfTime(waitVsyncs: waitVsyncs - 1)
            } else {
                beginKillRepton(audio)
            }

        case let .dying(step, waitVsyncs):
            if waitVsyncs > 0 {
                mode = .dying(step: step, waitVsyncs: waitVsyncs - 1)
            } else {
                switch step {
                case 0:
                    reptonPose = 15
                    drawRepton()
                    mode = .dying(step: 1, waitVsyncs: 6)
                case 1:
                    reptonPose = 14
                    drawRepton()
                    mode = .dying(step: 2, waitVsyncs: 6)
                case 2:
                    reptonPose = 13
                    drawRepton()
                    mode = .dying(step: 3, waitVsyncs: 6)
                case 3:
                    reptonPose = 14
                    drawRepton()
                    mode = .dying(step: 4, waitVsyncs: 6)
                case 4:
                    reptonPose = 15
                    drawRepton()
                    mode = .dying(step: 5, waitVsyncs: 6)
                case 5:
                    screen.blankSprite4x4(14, 14)
                    mode = .dying(step: 6, waitVsyncs: 24)
                default:
                    if !isRepton3 { checkReptonPickup(OBJ_EMPTY, audio) }
                    lives -= 1
                    if lives < 0 {
                        updateHiScore()
                        let lowest = highScores.map { $0.score }.min() ?? 0
                        if score >= lowest {
                            beginDissolve(.highScoreEntry)
                        } else {
                            renderHighScoreTable()
                            mode = .highScoreTable
                        }
                    } else {
                        resetLifeState()
                        beginDissolve(.status)
                    }
                }
            }

        case .miniMap:
            mainLoopCounter &+= 1
            let (rx, ry) = reptonMapPos()
            screen.drawMinimapMarker(rx, ry, mainLoopCounter & 0x10 == 0)
            if input.returnPressed {
                mapReturnToPlay = false
                renderStatusScreen()
                mode = .status
            } else if input.spacePressed || input.mapPressed {
                closeMinimap()
            }

        case .passwordEntry, .highScoreEntry:
            break

        case .highScoreTable:
            if input.spacePressed { startFreshGame(false) }

        case .completed:
            if input.spacePressed {
                level = 0
                loadLevel(0)
                resetLifeState()
                renderStatusScreen()
                mode = .status
            }
        }
    }

    // MARK: - Game lifecycle

    private func startOrResumeFromStatus(_ audio: SoundSink) {
        if isNewGameUnstarted && soundOn {
            mode = .introMusic(noteIdx: 0, waitVsyncs: 0)
        } else {
            beginDissolve(.levelDraw)
        }
    }

    private func restartGame() {
        restartHidesHs = true
        level = 0
        startedOnLevel = 0
        startFreshGame(true)
    }

    private func startFreshGame(_ hideHs: Bool) {
        restartHidesHs = hideHs
        lives = 3
        score = 0
        loadLevel(level)
        resetLifeState()
        renderStatusScreen()
        mode = .status
    }

    func resetLifeState() {
        if isRepton3 {
            resetR3LifeState()
            return
        }
        reptonPose = 10
        mainLoopCounter = 0
        idleCounter = 0
        timeLeft = 6000
        viewX = 2
        viewY = 2
        vertDir = 0
        horizDir = 0
        musicEnabled = false
    }

    func loadLevel(_ lvlIn: Int) {
        if isRepton3 {
            loadR3Level(lvlIn)
            return
        }
        let lvl = lvlIn % 12
        level = lvl
        diamondsLeft = 0
        for i in 0 ..< 1024 {
            let bit0 = (lvl * 1024 + i) * 5
            var obj: UInt8 = 0
            for b in 0 ..< 5 {
                let pos = bit0 + b
                obj |= ((ENCODED_MAPS[pos >> 3] >> UInt8(pos & 7)) & 1) << UInt8(b)
            }
            map[i] = obj
            if obj == OBJ_DIAMOND || obj == OBJ_SAFE { diamondsLeft += 1 }
        }
        monsters = [Monster](repeating: Monster(), count: 4)
    }

    func beginDissolve(_ target: DissolveTarget) {
        musicEnabled = false
        if isRepton3 { applyR3LevelPalette() } else { screen.setLevelPalette(SCREEN_COLOURS[level % 12]) }
        mode = .dissolve(passesLeft: 14, target: target)
    }

    func beginKillRepton(_ audio: SoundSink) {
        musicEnabled = false
        if soundOn { audio.sound(0x10, -15, 6, 2) }
        screen.palette[0] = 0
        mode = .dying(step: 0, waitVsyncs: 6)
        feel(.death)
    }

    private func updateHiScore() {
        if score > hiScore { hiScore = score }
    }

    func addScore(_ pts: UInt32) {
        score = min(score + pts, 999_999)
        updateHiScore()
    }

    func nextRand() -> UInt8 {
        rng = rng &* 1664525 &+ 1013904223
        return UInt8(truncatingIfNeeded: rng >> 24)
    }

    // MARK: - Map and tiles

    @inline(__always) private func getObject(_ x: Int, _ y: Int) -> UInt8 {
        x >= 32 || y >= 32 || x < 0 || y < 0 ? OBJ_OFFSCREEN_SOLID : map[y * 32 + x]
    }

    @inline(__always) private func setObject(_ x: Int, _ y: Int, _ val: UInt8) {
        if x < 32 && y < 32 { map[y * 32 + x] = val }
    }

    func lookupTile(_ tx: UInt8, _ ty: UInt8) -> UInt8 {
        if tx >= 128 || ty >= 128 { return OFFSCREEN_TILE }
        let obj = map[Int(ty >> 2) * 32 + Int(tx >> 2)]
        if obj >= 32 { return 0x73 }
        return OBJECT_TILES[Int(obj) * 16 + Int(ty & 3) * 4 + Int(tx & 3)]
    }

    private func drawRepton() {
        screen.drawSprite4x4(14, 14, REPTON_POSE_OFFSETS[reptonPose & 15])
    }

    @inline(__always) func worldToScreen(_ tx: UInt8, _ ty: UInt8) -> (Int, Int) {
        (Int(Int8(bitPattern: tx &- viewX)), Int(Int8(bitPattern: ty &- viewY)))
    }

    private func drawWorldSprite(_ tx: UInt8, _ ty: UInt8, _ offset: Int) {
        let (sx, sy) = worldToScreen(tx, ty)
        screen.drawSprite4x4(sx, sy, offset)
    }

    private func blankWorldSprite(_ tx: UInt8, _ ty: UInt8) {
        let (sx, sy) = worldToScreen(tx, ty)
        screen.blankSprite4x4(sx, sy)
    }

    private func drawWorldObjectTiles(_ ox: Int, _ oy: Int) {
        let tx0 = UInt8(truncatingIfNeeded: ox * 4), ty0 = UInt8(truncatingIfNeeded: oy * 4)
        for dy in 0 ..< UInt8(4) {
            for dx in 0 ..< UInt8(4) {
                let tx = tx0 &+ dx, ty = ty0 &+ dy
                let (sx, sy) = worldToScreen(tx, ty)
                if (0 ..< 32).contains(sx) && (0 ..< 32).contains(sy) {
                    screen.drawTile(sx, sy, lookupTile(tx, ty))
                }
            }
        }
    }

    // MARK: - Gameplay step (main_game_loop)

    private func stepGameplay(_ input: InputState, _ audio: SoundSink) {
        if (viewX &+ 2) & 3 == 0 && (viewY &+ 2) & 3 == 0 { checkReptonMovementInput(input) }

        if vertDir > 0 { moveReptonUp() } else if vertDir < 0 { moveReptonDown() }
        if horizDir < 0 { moveReptonLeft() } else if horizDir > 0 { moveReptonRight() }

        if vertDir != 0 { reptonPose = Int((viewY >> 2) & 1); lastVertDir = vertDir }
        if horizDir != 0 {
            let idx = Int((viewX >> 1) & 7)
            reptonPose = horizDir < 0 ? REPTON_MOVING_LEFT_SPRITES[idx] : REPTON_MOVING_RIGHT_SPRITES[idx]
        }

        if vertDir != 0 || horizDir != 0 {
            idleCounter = 0
        } else if idleCounter >= 128 {
            reptonPose = REPTON_STANDING_IDLE_SPRITES[Int((mainLoopCounter >> 4) & 3)]
            drawRepton()
        } else {
            idleCounter &+= 1
        }

        checkReptonPickup(OBJ_REPTON_MARKER, audio)
        if updateRocksAndEggs(audio) { return }
        checkReptonPickup(OBJ_EMPTY, audio)

        if diamondsLeft == 0 && (viewY &+ 2) & 3 == 0 && (viewX &+ 2) & 3 == 0 {
            musicEnabled = false
            audio.flushAll()
            if progress.markCompleted(level) { progress.save() }
            level += 1
            if level >= 12 {
                renderCompletedScreen()
                mode = .completed
            } else {
                loadLevel(level)
                resetLifeState()
                beginDissolve(.status)
            }
            return
        }

        if updateAllMonsters(audio) { return }

        if timeLeft > 0 {
            timeLeft -= 1
            if timeLeft == 0 {
                musicEnabled = false
                audio.flushAll()
                screen.palette[0] = 0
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
                screen.palette[0] = 0
            }
        } else {
            screen.palette[0] = 0
        }

        mainLoopCounter &+= 1
    }

    private func checkReptonMovementInput(_ input: InputState) {
        vertDir = 0
        horizDir = 0
        let upObj = getObject(Int((viewX &+ 14) >> 2), Int((viewY &+ 13) >> 2))
        if upObj >= OBJ_EARTH_1 && upObj != OBJ_EGG && upObj != OBJ_ROCK && input.up { vertDir += 1 }
        let dnObj = getObject(Int((viewX &+ 14) >> 2), Int((viewY &+ 18) >> 2))
        if dnObj >= OBJ_EARTH_1 && dnObj != OBJ_EGG && dnObj != OBJ_ROCK && input.down { vertDir -= 1 }
        if input.left { horizDir -= 1 }
        if input.right { horizDir += 1 }
        if vertDir != 0 { horizDir = 0 }
    }

    private func moveReptonDown() {
        screen.blankSprite4x4(14, 14)
        viewY &+= 1
        screen.scroll(256)
        drawRepton()
        let ty = viewY &+ 31
        for col in 0 ..< 32 { screen.drawTile(col, 31, lookupTile(viewX &+ UInt8(col), ty)) }
    }

    private func moveReptonUp() {
        screen.blankSprite4x4(14, 14)
        viewY &-= 1
        screen.scroll(-256)
        drawRepton()
        let ty = viewY
        for col in 0 ..< 32 { screen.drawTile(col, 0, lookupTile(viewX &+ UInt8(col), ty)) }
    }

    private func moveReptonLeft() {
        let p1x = Int((viewX &+ 13) >> 2), p1y = Int((viewY &+ 14) >> 2)
        let p1 = getObject(p1x, p1y)
        if p1 < OBJ_EARTH_1 { return }
        if p1 == OBJ_EGG || p1 == OBJ_ROCK {
            let p2x = Int((viewX &+ 9) >> 2)
            if getObject(p2x, p1y) != OBJ_EMPTY { return }
            setObject(p2x, p1y, p1)
            setObject(p1x, p1y, OBJ_EMPTY)
            blankWorldSprite(viewX &+ 10, viewY &+ 14)
            drawWorldSprite(viewX &+ 6, viewY &+ 14, p1 == OBJ_ROCK ? SPRITE_OFFSET_ROCK : SPRITE_OFFSET_EGG)
        }
        screen.blankSprite4x4(14, 14)
        viewX &-= 1
        screen.scroll(-8)
        drawRepton()
        let tx = viewX
        for row in 0 ..< 32 { screen.drawTile(0, row, lookupTile(tx, viewY &+ UInt8(row))) }
    }

    private func moveReptonRight() {
        let p1x = Int((viewX &+ 18) >> 2), p1y = Int((viewY &+ 14) >> 2)
        let p1 = getObject(p1x, p1y)
        if p1 < OBJ_EARTH_1 { return }
        if p1 == OBJ_EGG || p1 == OBJ_ROCK {
            let p2x = Int((viewX &+ 22) >> 2)
            if getObject(p2x, p1y) != OBJ_EMPTY { return }
            setObject(p2x, p1y, p1)
            setObject(p1x, p1y, OBJ_EMPTY)
            blankWorldSprite(viewX &+ 18, viewY &+ 14)
            drawWorldSprite(viewX &+ 22, viewY &+ 14, p1 == OBJ_ROCK ? SPRITE_OFFSET_ROCK : SPRITE_OFFSET_EGG)
        }
        screen.blankSprite4x4(14, 14)
        viewX &+= 1
        screen.scroll(8)
        drawRepton()
        let tx = viewX &+ 31
        for row in 0 ..< 32 { screen.drawTile(31, row, lookupTile(tx, viewY &+ UInt8(row))) }
    }

    private func checkReptonPickup(_ writeVal: UInt8, _ audio: SoundSink) {
        let corners = [(viewX &+ 14, viewY &+ 14), (viewX &+ 14, viewY &+ 17), (viewX &+ 17, viewY &+ 14)]
        for (tx, ty) in corners {
            let ox = Int(tx >> 2), oy = Int(ty >> 2)
            if ox >= 32 || oy >= 32 { continue }
            let obj = map[oy * 32 + ox]
            if obj == OBJ_DIAMOND {
                if diamondsLeft > 0 { diamondsLeft -= 1 }
                addScore(50)
                if soundOn { audio.sound(0x13, 1, 200, 1) }
            }
            if (OBJ_EARTH_1 ... OBJ_EARTH_3).contains(obj) { addScore(1) }
            if obj == OBJ_KEY { unlockAllSafes() }
            map[oy * 32 + ox] = writeVal
        }
    }

    private func unlockAllSafes() {
        for y in (0 ..< 32).reversed() {
            for x in (0 ..< 32).reversed() where map[y * 32 + x] == OBJ_SAFE {
                map[y * 32 + x] = OBJ_DIAMOND
                drawWorldObjectTiles(x, y)
            }
        }
    }

    // MARK: - Rocks and eggs

    private func playDropSound(_ y: Int, _ audio: SoundSink) {
        if soundOn {
            let amp = Int16(y) / 4 - 15
            audio.sound(0x10, min(max(amp, -15), -1), 4, 2)
        }
    }

    private func moveFallingObject(_ srcX: Int, _ srcY: Int, _ dstX: Int, _ dstY: Int, _ obj: UInt8,
                                   _ audio: SoundSink) -> Bool {
        map[srcY * 32 + srcX] = OBJ_EMPTY
        map[dstY * 32 + dstX] = obj
        playDropSound(srcY, audio)
        blankWorldSprite(UInt8(truncatingIfNeeded: srcX * 4), UInt8(truncatingIfNeeded: srcY * 4))
        drawWorldSprite(UInt8(truncatingIfNeeded: dstX * 4), UInt8(truncatingIfNeeded: dstY * 4),
                        obj == OBJ_ROCK ? SPRITE_OFFSET_ROCK : SPRITE_OFFSET_EGG)
        let under = dstY + 1 < 32 ? map[(dstY + 1) * 32 + dstX] : OBJ_OFFSCREEN_SOLID
        if under == OBJ_REPTON_MARKER {
            beginKillRepton(audio)
            return true
        }
        if under != OBJ_EMPTY { feelThud(dstX, dstY) }
        if obj == OBJ_EGG && under != OBJ_EMPTY { crackEgg(dstX, dstY) }
        return false
    }

    private func updateRocksAndEggs(_ audio: SoundSink) -> Bool {
        for y in (0 ... 30).reversed() {
            for x in (0 ... 31).reversed() {
                let obj = map[y * 32 + x]
                if obj != OBJ_EGG && obj != OBJ_ROCK { continue }
                let below = map[(y + 1) * 32 + x]
                if below == OBJ_EMPTY {
                    if moveFallingObject(x, y, x, y + 1, obj, audio) { return true }
                } else {
                    let canLeft: Bool, canRight: Bool
                    switch below {
                    case OBJ_DIAMOND, OBJ_ROCK, OBJ_EGG, OBJ_HORIZ_OVALS: (canLeft, canRight) = (true, true)
                    case OBJ_TL_ROUND_BRICK, OBJ_TL_ROUND_SOLID: (canLeft, canRight) = (true, false)
                    case OBJ_TR_ROUND_BRICK, OBJ_TR_ROUND_SOLID: (canLeft, canRight) = (false, true)
                    default: (canLeft, canRight) = (false, false)
                    }
                    if canLeft && x > 0 && map[y * 32 + x - 1] == OBJ_EMPTY && map[(y + 1) * 32 + x - 1] == OBJ_EMPTY {
                        if moveFallingObject(x, y, x - 1, y + 1, obj, audio) { return true }
                    } else if canRight && x < 31 && map[y * 32 + x + 1] == OBJ_EMPTY
                        && map[(y + 1) * 32 + x + 1] == OBJ_EMPTY
                        && moveFallingObject(x, y, x + 1, y + 1, obj, audio) {
                        return true
                    }
                }
            }
        }
        return false
    }

    // MARK: - Monsters

    private func crackEgg(_ ox: Int, _ oy: Int) {
        setObject(ox, oy, OBJ_EMPTY)
        for i in 0 ..< 4 where !monsters[i].active {
            monsters[i] = Monster(active: true, xpos: UInt8(truncatingIfNeeded: ox * 4),
                                  ypos: UInt8(truncatingIfNeeded: oy * 4), dx: 0, dy: 0, waitCounter: 0)
            break
        }
    }

    private func drawAllMonsters() {
        let walking = mainLoopCounter & 0x08 != 0 ? SPRITE_OFFSET_MONSTER_RIGHT : SPRITE_OFFSET_MONSTER_LEFT
        for m in monsters where m.active {
            let sprite = m.waitCounter < 64 ? SPRITE_OFFSET_CRACKED_EGG
                : m.waitCounter < 128 ? SPRITE_OFFSET_MONSTER_STANDING : walking
            drawWorldSprite(m.xpos, m.ypos, sprite)
        }
    }

    private func updateAllMonsters(_ audio: SoundSink) -> Bool {
        let repX = viewX &+ 15, repY = viewY &+ 15
        for i in 0 ..< 4 {
            if !monsters[i].active { continue }
            let mx = monsters[i].xpos, my = monsters[i].ypos
            if mx &+ 4 >= repX && my &+ 4 >= repY && repX &+ 2 >= mx && repY &+ 2 >= my
                && abs(Int16(mx) - Int16(repX)) <= 4 && abs(Int16(my) - Int16(repY)) <= 4 {
                beginKillRepton(audio)
                return true
            }
            if monsters[i].waitCounter < 128 {
                let w = monsters[i].waitCounter
                monsters[i].waitCounter = w > 252 ? 255 : w + 3
                if w < 64, monsters[i].waitCounter >= 64 { feelHatch(Int(mx >> 2), Int(my >> 2)) }
                drawWorldSprite(mx, my, monsters[i].waitCounter < 64 ? SPRITE_OFFSET_CRACKED_EGG : SPRITE_OFFSET_MONSTER_STANDING)
                checkMonsterCrushed(i, audio)
                continue
            }
            if mx & 3 == 0 && my & 3 == 0 { chooseMonsterDirection(i) }
            blankWorldSprite(mx, my)
            let nx = UInt8(min(max(Int16(mx) + Int16(monsters[i].dx), 0), 124))
            let ny = UInt8(min(max(Int16(my) + Int16(monsters[i].dy), 0), 124))
            monsters[i].xpos = nx
            monsters[i].ypos = ny
            drawWorldSprite(nx, ny, mainLoopCounter & 0x08 != 0 ? SPRITE_OFFSET_MONSTER_RIGHT : SPRITE_OFFSET_MONSTER_LEFT)
            checkMonsterCrushed(i, audio)
        }
        return false
    }

    private func chooseMonsterDirection(_ i: Int) {
        monsters[i].dx = 0
        monsters[i].dy = 0
        let mx = monsters[i].xpos, my = monsters[i].ypos
        let repX = viewX &+ 14, repY = viewY &+ 14
        let tryHoriz = nextRand() & 1 != 0 && mx != repX
        if tryHoriz {
            if repX < mx {
                if getObject(Int((mx &- 1) >> 2), Int(my >> 2)) == OBJ_EMPTY { monsters[i].dx = -1 }
            } else {
                if getObject(Int((mx &+ 4) >> 2), Int(my >> 2)) == OBJ_EMPTY { monsters[i].dx = 1 }
            }
        } else if repY >= my {
            if getObject(Int(mx >> 2), Int((my &+ 4) >> 2)) == OBJ_EMPTY { monsters[i].dy = 1 }
        } else {
            if getObject(Int(mx >> 2), Int((my &- 1) >> 2)) == OBJ_EMPTY { monsters[i].dy = -1 }
        }
    }

    private func checkMonsterCrushed(_ i: Int, _ audio: SoundSink) {
        let mx = monsters[i].xpos, my = monsters[i].ypos
        let checks = [(Int(mx >> 2), Int(my >> 2)), (Int(mx >> 2), Int((my &+ 3) >> 2)),
                      (Int((mx &+ 3) >> 2), Int(my >> 2)), (Int((mx &+ 3) >> 2), Int((my &+ 3) >> 2))]
        for (ox, oy) in checks where getObject(ox, oy) == OBJ_ROCK {
            blankWorldSprite(mx, my)
            if soundOn { audio.sound(0x10, 1, 1, 1) }
            drawWorldSprite(UInt8(truncatingIfNeeded: ox * 4), UInt8(truncatingIfNeeded: oy * 4), SPRITE_OFFSET_ROCK)
            monsters[i].active = false
            return
        }
    }

    // MARK: - Screens

    private func drawTitle() {
        if blockTitle {
            screen.drawBlockTitle("REPTON+", 2, rows: [2, 2, 2, 3, 3, 3, 1, 1])
        } else {
            screen.drawReptonLogoShifted(1, 1)
            drawPlus()
        }
        screen.colourMask = 0xF0
        let banner = isRepton3 ? "Repton Plus - \(currentPackName)" : "Repton Plus - Repton 1"
        let clamped = prefixScalars(banner, 30)
        screen.writeStr(max(0, 32 - clamped.utf8.count) / 2, 8, clamped)
    }

    private func drawPlus() {
        screen.drawRawCell(30, 2, PLUS_TOP)
        screen.drawRawCell(31, 2, PLUS_TOP_R)
        screen.drawRawCell(30, 3, PLUS_MID_L)
        screen.drawRawCell(31, 3, PLUS_MID_R)
        screen.drawRawCell(30, 4, PLUS_BOT)
        screen.drawRawCell(31, 4, PLUS_BOT_R)
    }

    private func renderStatusScreen() {
        updateHiScore()
        screen.clear()
        screen.resetDefaultPalette()
        drawTitle()
        screen.colourMask = 0x0F
        screen.writeBytes(11, 10, [0x83] + Array("Score :".utf8))
        screen.writeBytes(8, 12, Array("Hi-score :".utf8))
        screen.writeBytes(12, 14, Array("Time :".utf8))
        screen.writeBytes(11, 16, Array("Lives :".utf8))
        screen.writeBytes(8, 18, Array("Diamonds :".utf8))
        screen.writeBytes(10, 20, Array("Screen :       ".utf8) + [0x83] + Array("(M-Map)".utf8))
        screen.writeBytes(11, 22, Array("Sound :       ".utf8) + [0x83] + Array("(S/Q)".utf8))
        screen.writeBytes(11, 24, Array("Music :       (D/W)".utf8))
        screen.writeBytes(8, 26, Array("Password :".utf8))
        screen.writeBytes(2, 28, [0x81] + Array("Press".utf8) + [0x82] + Array(" ESCAPE".utf8) + [0x81] + Array(" to kill yourself".utf8))
        screen.writeBytes(2, 29, [0x81] + Array("Press".utf8) + [0x82] + Array(" RETURN".utf8) + [0x81] + Array(" to get back here".utf8))
        screen.writeBytes(2, 30, [0x81] + Array("Press".utf8) + [0x82] + Array(" SPACE ".utf8) + [0x81] + Array(" to play game".utf8))
        if isNewGameUnstarted {
            screen.writeBytes(2, 31, [0x81] + Array("Press ".utf8) + [0x82] + Array("P ".utf8) + [0x81] + Array("to enter password".utf8))
        } else {
            screen.writeBytes(2, 31, [0x81] + Array("Press ".utf8) + [0x82] + Array("R ".utf8) + [0x81] + Array("to restart    ".utf8))
        }
        screen.colourMask = 0x0F
        screen.writeNumber(19, 10, score)
        screen.writeNumber(19, 12, hiScore)
        screen.writeNumber(19, 14, timeLeft)
        screen.writeNumber(19, 16, UInt32(max(lives + 1, 0)))
        screen.writeStr(19, 18, diamondsLeft >= 10 ? "Plenty!" : String(diamondsLeft))
        screen.writeStr(19, 20, String(UnicodeScalar(UInt8(truncatingIfNeeded: 65 + level))))
        updateStatusSoundMusic()
    }

    private func updateStatusSoundMusic() {
        screen.colourMask = 0x0F
        screen.writeStr(19, 22, soundOn ? "On " : "Off")
        screen.writeStr(19, 24, musicOn ? "On " : "Off")
        screen.writeStr(19, 26, prefixScalars(currentPassword(level), 12))
    }

    private func closeMinimap() {
        if mapReturnToPlay {
            mapReturnToPlay = false
            beginDissolve(.levelDraw)
        } else {
            renderStatusScreen()
            mode = .status
        }
    }

    public func openPasswordScreen(_ fromPlaying: Bool, _ audio: SoundSink) {
        levelsReturnToPlay = fromPlaying
        musicEnabled = false
        audio.flushAll()
        textBuf = ""
        passwordError = false
        hoveredPasswordRow = nil
        hoveredCollectionTab = nil
        hoveredPackTab = nil
        browsingPackIdx = packIdx
        selectedLevel = progress.firstUncompletedUnlockedIn(packs[browsingPackIdx].id, packs[browsingPackIdx].numLevels)
        navPrevUp = false
        navPrevDown = false
        navPrevLeft = false
        navPrevRight = false
        renderPasswordScreen()
        mode = .passwordEntry
    }

    public func closePasswordScreen() {
        passwordError = false
        hoveredPasswordRow = nil
        hoveredCollectionTab = nil
        hoveredPackTab = nil
        if levelsReturnToPlay {
            levelsReturnToPlay = false
            beginDissolve(.levelDraw)
        } else {
            renderStatusScreen()
            mode = .status
        }
    }

    public func availableCollections() -> [PackCollection] {
        var cols: [PackCollection] = []
        for p in packs where !cols.contains(p.collection) { cols.append(p.collection) }
        return cols
    }

    public func packsInCollection(_ col: PackCollection) -> [Int] {
        packs.indices.filter { packs[$0].collection == col }
    }

    public func selectBrowsingCollection(_ col: PackCollection) {
        if packs[browsingPackIdx].collection == col { return }
        if let first = packsInCollection(col).first { selectBrowsingPack(first) }
    }

    public func selectBrowsingPack(_ idx: Int) {
        if idx >= packs.count || idx == browsingPackIdx { return }
        browsingPackIdx = idx
        hoveredPasswordRow = nil
        passwordError = false
        selectedLevel = progress.firstUncompletedUnlockedIn(packs[idx].id, packs[idx].numLevels)
        if mode == .passwordEntry { renderPasswordScreen() }
    }

    public func stepBrowsingPack(_ delta: Int) {
        if packs.isEmpty { return }
        let n = packs.count
        selectBrowsingPack(((browsingPackIdx + delta) % n + n) % n)
    }

    public func launchLevel(_ pIdxIn: Int, _ lvlIn: Int, _ audio: SoundSink) {
        let pIdx = min(pIdxIn, max(packs.count - 1, 0))
        let n = packs[pIdx].numLevels
        let lvl = min(lvlIn, max(n - 1, 0))
        if !progress.isUnlockedIn(packs[pIdx].id, lvl, n) { return }
        packIdx = pIdx
        browsingPackIdx = pIdx
        levelsReturnToPlay = false
        passwordError = false
        hoveredPasswordRow = nil
        hoveredCollectionTab = nil
        hoveredPackTab = nil
        level = lvl
        startedOnLevel = lvl
        lives = 3
        score = 0
        loadLevel(lvl)
        resetLifeState()
        startOrResumeFromStatus(audio)
    }

    public func handlePasswordNav(up: Bool, down: Bool, left: Bool, right: Bool, launch: Bool, cancel: Bool,
                                  _ audio: SoundSink) {
        let upEdge = up && !navPrevUp, downEdge = down && !navPrevDown
        let leftEdge = left && !navPrevLeft, rightEdge = right && !navPrevRight
        navPrevUp = up
        navPrevDown = down
        navPrevLeft = left
        navPrevRight = right
        if cancel {
            closePasswordScreen()
        } else if leftEdge {
            stepBrowsingPack(-1)
        } else if rightEdge {
            stepBrowsingPack(1)
        } else if upEdge {
            selectedLevel = progress.stepUnlockedIn(packs[browsingPackIdx].id, selectedLevel, -1, packs[browsingPackIdx].numLevels)
            renderPasswordScreen()
        } else if downEdge {
            selectedLevel = progress.stepUnlockedIn(packs[browsingPackIdx].id, selectedLevel, 1, packs[browsingPackIdx].numLevels)
            renderPasswordScreen()
        } else if launch {
            launchLevel(browsingPackIdx, selectedLevel, audio)
        }
    }

    /// Hi-Res row 1 (the game tabs, y 66-98).
    public func collectionTabAt(_ fx: Float, _ fy: Float, _ hires: Bool) -> PackCollection? {
        if !hires || mode != .passwordEntry { return nil }
        let cols = availableCollections()
        if cols.count <= 1 || !(104.0 ... 856.0).contains(fx) || !(66.0 ... 98.0).contains(fy) { return nil }
        let count = cols.count
        let tabW: Float = (752.0 - 8.0 * Float(max(count - 1, 0))) / Float(count)
        let relX = fx - 104.0
        let idx = Int(relX / (tabW + 8.0))
        let inTab = relX - Float(idx) * (tabW + 8.0)
        return idx < count && inTab <= tabW ? cols[idx] : nil
    }

    /// Hi-Res row 2 (the pack tabs in the game), or the BBC picture's arrows.
    public func packTabAt(_ fx: Float, _ fy: Float, _ hires: Bool) -> Int? {
        if mode != .passwordEntry || packs.count <= 1 { return nil }
        if hires {
            if !(104.0 ... 856.0).contains(fx) || !(106.0 ... 138.0).contains(fy) { return nil }
            let sub = packsInCollection(packs[browsingPackIdx].collection)
            if sub.count <= 1 { return nil }
            let count = min(sub.count, 6)
            let tabW: Float = (752.0 - 8.0 * Float(max(count - 1, 0))) / Float(count)
            let relX = fx - 104.0
            let idx = Int(relX / (tabW + 8.0))
            let inTab = relX - Float(idx) * (tabW + 8.0)
            return idx < count && inTab <= tabW ? sub[idx] : nil
        }
        if !(72.0 ... 96.0).contains(fy) { return nil }
        let col = Int((fx - 96.0) / 24.0)
        let n = packs.count
        if (0 ... 4).contains(col) { return ((browsingPackIdx - 1) % n + n) % n }
        if (27 ... 31).contains(col) { return (browsingPackIdx + 1) % n }
        return nil
    }

    /// The level row under a 960 x 768 mouse position on the password screen, if unlocked.
    public func passwordRowAt(_ fx: Float, _ fy: Float, _ hires: Bool) -> Int? {
        if mode != .passwordEntry { return nil }
        let n = packs[browsingPackIdx].numLevels
        let lvl: Int
        if hires {
            if !(104.0 ... 856.0).contains(fx) || fy < 252.0 { return nil }
            let relY = fy - 252.0
            let row = Int(relY / 37.0)
            let inRow = relY - Float(row) * 37.0
            guard row < n && inRow <= 32.0 else { return nil }
            lvl = row
        } else {
            if !(96.0 ... 864.0).contains(fx) || fy < 168.0 { return nil }
            let charRow = Int(fy / 24.0)
            let rowIdx = max(charRow - 7, 0) / 2
            guard charRow >= 7 && (charRow - 7) % 2 == 0 && rowIdx < n else { return nil }
            lvl = rowIdx
        }
        return progress.isUnlockedIn(packs[browsingPackIdx].id, lvl, n) ? lvl : nil
    }

    public func setHoveredPasswordRow(_ row: Int?) {
        if hoveredPasswordRow != row {
            hoveredPasswordRow = row
            if mode == .passwordEntry { renderPasswordScreen() }
        }
    }

    private func renderPasswordScreen() {
        screen.clear()
        screen.resetDefaultPalette()
        screen.colourMask = 0xF0
        screen.writeStr(4, 1, "PASSWORDS - LEVEL SELECT")
        let packLabel = "Pack: \(packs[browsingPackIdx].name) (\(browsingPackIdx + 1)/\(packs.count))"
        screen.drawLeftArrow(1, 3, 0xFF)
        screen.colourMask = 0xF0
        let clampedPack = prefixScalars(packLabel, 25)
        screen.writeStr(3 + max(0, 26 - clampedPack.utf8.count) / 2, 3, clampedPack)
        screen.drawPlayArrow(30, 3, 0xFF)

        screen.colourMask = 0xFF
        screen.writeStr(1, 5, "Type:")
        screen.colourMask = 0xF0
        screen.writeStr(7, 5, padTo22(textBuf + "-"))
        if passwordError {
            screen.colourMask = 0x0F
            screen.writeStr(4, 6, "Password not recognised")
        }

        let pid = packs[browsingPackIdx].id
        let n = packs[browsingPackIdx].numLevels
        let nextLvl = progress.firstUncompletedUnlockedIn(pid, n)
        let activeRow = hoveredPasswordRow ?? selectedLevel
        for lvl in 0 ..< n {
            let y = 7 + lvl * 2
            if y >= 30 { break }
            let letter = String(UnicodeScalar(UInt8(truncatingIfNeeded: 65 + lvl)))
            let unlocked = progress.isUnlockedIn(pid, lvl, n)
            let completed = progress.isCompletedIn(pid, lvl, n)
            let isActive = unlocked && lvl == activeRow
            if isActive {
                screen.drawPlayArrow(1, y, 0xF0)
                screen.colourMask = 0xF0
            } else if unlocked {
                screen.colourMask = 0xFF
            } else {
                screen.colourMask = 0x0F
            }
            let tag = completed ? "DONE" : unlocked && lvl == nextLvl ? "NEXT" : unlocked ? "OPEN" : "----"
            let pw = unlocked ? passwordForPack(browsingPackIdx, lvl) : "--------"
            screen.writeStr(3, y, prefixScalars("\(letter) \(tag) \(pw)", 25))
            if unlocked { screen.drawPlayArrow(30, y, isActive ? 0xF0 : 0xFF) }
        }
        screen.colourMask = 0x0F
        screen.writeStr(1, 31, "L/R:Pack  Click:Play  ESC:Back")
    }

    private func renderMinimap() {
        if isRepton3 {
            renderR3Minimap()
            return
        }
        screen.clear()
        screen.setMinimapPalette()
        for y in 0 ..< 32 {
            for x in 0 ..< 32 { screen.drawTile(x, y, MINIMAP_CHARS[min(Int(map[y * 32 + x]), 31)]) }
        }
        let (rx, ry) = reptonMapPos()
        screen.drawMinimapMarker(rx, ry, true)
    }

    private func renderHighScoreEntry() {
        textBuf = ""
        screen.clear()
        screen.resetDefaultPalette()
        if blockTitle {
            screen.drawBlockTitle("REPTON+", 4, rows: [2, 2, 2, 3, 3, 3, 1, 1])
        } else {
            screen.drawReptonLogo(3)
        }
        screen.colourMask = 0xF0
        screen.writeBytes(0, 15, Array("Congratulations. ".utf8) + [0x83] + Array("Enter your name".utf8))
        screen.colourMask = 0xFF
        screen.writeStr(2, 22, "&")
        screen.writeStr(25, 22, "&")
    }

    private func renderHighScoreTable() {
        screen.clear()
        screen.resetDefaultPalette()
        drawTitle()
        screen.colourMask = 0x0F
        screen.writeBytes(4, 29, [0x81] + Array("Press ".utf8) + [0x82] + Array("SPACE BAR ".utf8) + [0x81] + Array("to play".utf8))
        screen.colourMask = 0xF0
        for (i, e) in highScores.prefix(8).enumerated() {
            let y = 10 + i * 2
            screen.writeStr(0, y, "\(i + 1).")
            screen.writeNumber(3, y, e.score)
            screen.writeStr(10, y, prefixScalars(e.name, 22))
        }
        screen.writeStr(8, 26, "Last Score : ")
        screen.writeNumber(21, 26, score)
    }

    func renderCompletedScreen() {
        screen.clear()
        screen.resetDefaultPalette()
        screen.drawFinishedBanner()
        screen.writeBytes(10, 30, [0x81] + Array("Press ".utf8) + [0x82] + Array("SPACE".utf8))
        if startedOnLevel == 0 {
            screen.writeBytes(0, 16, [0x81] + Array("Amazing!  Now try again.".utf8))
        } else {
            screen.writeBytes(0, 16, [0x81] + Array("Well done.  Now do that from thevery start of screen one.".utf8))
        }
    }
}
