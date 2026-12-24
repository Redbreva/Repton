// The proof harness: runs a script of key presses, mouse moves and controller readings through
// the driver frame by frame and logs, for every frame, the game state, the FNV-1a hash of the
// picture shown, every sound sent, and a hash of the 960 stereo samples the sound chip makes from
// them. The Rust v1.0 trace harness prints the same log for the same script.

import Foundation

public func fnvWords(_ words: [UInt32], _ count: Int) -> UInt64 {
    var h: UInt64 = 0xcbf2_9ce4_8422_2325
    words.withUnsafeBufferPointer { w in
        for i in 0 ..< count {
            h ^= UInt64(w[i])
            h = h &* 0x0000_0100_0000_01B3
        }
    }
    return h
}

public func fnvLines(_ lines: [String]) -> UInt64 {
    var h: UInt64 = 0xcbf2_9ce4_8422_2325
    for l in lines {
        for b in l.utf8 {
            h ^= UInt64(b)
            h = h &* 0x0000_0100_0000_01B3
        }
        h ^= 0x0A
        h = h &* 0x0000_0100_0000_01B3
    }
    return h
}

func hex64(_ v: UInt64) -> String {
    let s = String(v, radix: 16)
    return String(repeating: "0", count: 16 - s.count) + s
}

private let KEY_NAMES: [String: Key] = {
    var m: [String: Key] = [:]
    let letters: [Key] = [.a, .b, .c, .d, .e, .f, .g, .h, .i, .j, .k, .l, .m, .n, .o, .p, .q, .r, .s, .t, .u, .v, .w, .x, .y, .z]
    for (i, k) in letters.enumerated() { m[String(UnicodeScalar(UInt8(65 + i)))] = k }
    let digits: [Key] = [.n0, .n1, .n2, .n3, .n4, .n5, .n6, .n7, .n8, .n9]
    for (i, k) in digits.enumerated() { m[String(i)] = k }
    for (i, k) in F_KEYS.enumerated() { m["F\(i + 1)"] = k }
    m["SPACE"] = .space; m["MINUS"] = .minus; m["PERIOD"] = .period; m["COMMA"] = .comma
    m["SLASH"] = .slash; m["SEMICOLON"] = .semicolon; m["UP"] = .up; m["DOWN"] = .down
    m["LEFT"] = .left; m["RIGHT"] = .right; m["ENTER"] = .enter; m["ESCAPE"] = .escape
    m["BACKSPACE"] = .backspace; m["DELETE"] = .delete; m["LSHIFT"] = .leftShift; m["RSHIFT"] = .rightShift
    return m
}()

/// Records what the game sends to the sound chip during a frame.
public final class TraceSink: SoundSink {
    public var events: [SoundEvent] = []
    public var hiresCalls: [Bool] = []
    public init() {}
    public func push(_ ev: SoundEvent) { events.append(ev) }
    public func setHires(_ enabled: Bool) { hiresCalls.append(enabled) }
}

func describe(_ ev: SoundEvent) -> String {
    switch ev {
    case let .sound(c, a, p, d): return "S \(c) \(a) \(p) \(d)"
    case let .envelope(b): return "E " + b.map(String.init).joined(separator: ",")
    case let .flush(n): return "F \(n)"
    case .flushAll: return "FA"
    case .tick: return "T"
    }
}

func describe(_ m: GameMode) -> String {
    func t(_ d: DissolveTarget) -> String {
        switch d {
        case .status: return "Status"
        case .miniMap: return "MiniMap"
        case .levelDraw: return "LevelDraw"
        case .highScoreEntry: return "HighScoreEntry"
        }
    }
    switch m {
    case .status: return "Status"
    case let .introMusic(n, w): return "Intro:\(n):\(w)"
    case let .dissolve(p, d): return "Dissolve:\(p):\(t(d))"
    case let .levelDraw(r): return "LevelDraw:\(r)"
    case .playing: return "Playing"
    case let .outOfTime(w): return "OutOfTime:\(w)"
    case let .dying(s, w): return "Dying:\(s):\(w)"
    case .miniMap: return "MiniMap"
    case .passwordEntry: return "Password"
    case .highScoreEntry: return "HSEntry"
    case .highScoreTable: return "HSTable"
    case .completed: return "Completed"
    }
}

/// A trace script: "<frame> <command> [args]" lines, applied at the start of that frame.
public struct TraceScript {
    var byFrame: [Int: [[String]]] = [:]

    public init(_ text: String) {
        for raw in text.split(separator: "\n") {
            let line = raw.split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false).first ?? ""
            let parts = line.split(separator: " ").map(String.init)
            guard parts.count >= 2, let f = Int(parts[0]) else { continue }
            byFrame[f, default: []].append(Array(parts.dropFirst()))
        }
    }

    func commands(_ f: Int) -> [[String]] { byFrame[f] ?? [] }
}

/// Window, mouse and controller state the script changes as it goes.
final class ScriptState {
    var down: Set<Key> = []
    var releaseNext: [Key] = []
    var unclickNext = false
    var mouse: (Float, Float)?
    var mouseDown = false
    var fullscreen = false
    var cmdDown = false
    var pad: PadReading?

    /// Apply frame f's commands; returns the frame's input.
    func input(_ script: TraceScript, _ f: Int) -> FrameInput {
        for k in releaseNext { down.remove(k) }
        releaseNext = []
        if unclickNext { mouseDown = false; unclickNext = false }
        var inp = FrameInput()
        for c in script.commands(f) {
            switch c[0] {
            case "press", "tap":
                let k = KEY_NAMES[c[1]]!
                down.insert(k)
                inp.pressed.append(k)
                inp.pressedRepeat.append(k)
                if c[0] == "tap" { releaseNext.append(k) }
            case "release": down.remove(KEY_NAMES[c[1]]!)
            case "repeat": inp.pressedRepeat.append(KEY_NAMES[c[1]]!)
            case "mouse": mouse = c[1] == "off" ? nil : (Float(c[1])!, Float(c[2])!)
            case "click":
                mouseDown = true
                unclickNext = true
            case "hold": mouseDown = true
            case "unhold": mouseDown = false
            case "fullscreen": fullscreen = c[1] == "1"
            case "cmd": cmdDown = c[1] == "1"
            case "cmdf": inp.cmdFPressed = true
            case "cmdv":
                inp.cmdVPressed = true
                inp.clipboard = c.dropFirst().joined(separator: " ")
            case "pad":
                switch c[1] {
                case "connect":
                    var r = PadReading()
                    r.isPlayStation = c[2] == "ps"
                    pad = r
                case "disconnect": pad = nil
                case "stick":
                    pad?.stickX = Float(c[2])!
                    pad?.stickY = Float(c[3])!
                default:
                    let on = c[2] == "1"
                    switch c[1] {
                    case "south": pad?.south = on
                    case "east": pad?.east = on
                    case "north": pad?.north = on
                    case "lb": pad?.leftShoulder = on
                    case "rb": pad?.rightShoulder = on
                    case "start": pad?.start = on
                    case "select": pad?.select = on
                    case "up": pad?.dpadUp = on
                    case "down": pad?.dpadDown = on
                    case "left": pad?.dpadLeft = on
                    case "right": pad?.dpadRight = on
                    default: fatalError("bad pad command \(c)")
                    }
                }
            default: fatalError("bad trace command \(c)")
            }
        }
        inp.down = down
        inp.mouse = mouse
        inp.mouseDown = mouseDown
        inp.fullscreen = fullscreen
        inp.cmdDown = cmdDown
        return inp
    }
}

final class TraceHost: DriverHost {
    weak var state: ScriptState?
    func toggleFullscreen() { state?.fullscreen.toggle() }
}

public enum Trace {
    /// Run Repton for `frames` frames. HOME must point at an empty folder.
    /// `onFrame`, if given, is handed each frame's number, picture, width, height, key strip and
    /// the strip's lit button after it is drawn.
    public static func runRepton(script text: String, frames: Int, pixarDiorama: Bool = false,
                                 onFrame: ((Int, [UInt32], Int, Int, StripState, Int?) -> Void)? = nil) -> [String] {
        let script = TraceScript(text)
        let state = ScriptState()
        let sink = TraceSink()
        let host = TraceHost()
        host.state = state
        let pad = Pad(reader: { [unowned state] in state.pad })
        let drv = ReptonDriver(audio: sink, pad: pad, host: host, pixarDiorama: pixarDiorama)
        let synth = BbcSoundState(sampleRate: 48_000)
        var synthHires = false
        var lines: [String] = []
        var samples = [UInt32](repeating: 0, count: 960 * 2)
        for f in 0 ..< frames {
            let inp = state.input(script, f)
            sink.events = []
            sink.hiresCalls = []
            drv.frame(inp)
            for h in sink.hiresCalls {
                synthHires = h
                lines.append("\(f) hires \(h ? 1 : 0)")
            }
            for ev in sink.events { lines.append("\(f) snd \(describe(ev))") }
            synth.setHires(synthHires)
            for ev in sink.events { synth.handleEvent(ev) }
            for i in 0 ..< 960 {
                let (l, r) = synth.nextStereoSample(48_000.0)
                samples[i * 2] = l.bitPattern
                samples[i * 2 + 1] = r.bitPattern
            }
            let g = drv.game
            let fb = drv.showingHiRes ? fnvWords(drv.fbHi, HIRES_W * HIRES_H) : fnvWords(drv.fbLo, WIN_W * WIN_H)
            if let cb = onFrame {
                if drv.showingHiRes { cb(f, drv.fbHi, HIRES_W, HIRES_H, drv.strip, drv.stripHover) } else { cb(f, drv.fbLo, WIN_W, WIN_H, drv.strip, drv.stripHover) }
            }
            let (vx, vy) = g.viewPos
            lines.append("\(f) \(describe(g.mode)) L\(g.level) P\(g.packIdx) S\(g.score) H\(g.hiScore) T\(g.timeLeft) "
                + "V\(g.lives) D\(g.diamondsLeft) X\(vx) Y\(vy) R\(g.reptonPose) "
                + "fb=\(hex64(fb)) a=\(hex64(fnvWords(samples, 1920)))")
        }
        return lines
    }

    /// Run Repton Two for `frames` frames. HOME must point at an empty folder. With `fixes`
    /// false it runs exactly as v1.0 did; true turns on the 2.0 changes (backing out when stuck).
    public static func runReptonTwo(script text: String, frames: Int, fixes: Bool = false, pixarDiorama: Bool = false,
                                    onFrame: ((Int, [UInt32], Int, Int, StripState, Int?) -> Void)? = nil) -> [String] {
        let script = TraceScript(text)
        let state = ScriptState()
        let sink = TraceSink()
        let host = TraceHost()
        host.state = state
        let pad = Pad(reader: { [unowned state] in state.pad })
        let drv = ReptonTwoDriver(audio: sink, pad: pad, host: host, pixarDiorama: pixarDiorama)
        drv.game.backOutWhenStuck = fixes
        let synth = BbcSoundState(sampleRate: 48_000)
        var synthHires = false
        var lines: [String] = []
        var samples = [UInt32](repeating: 0, count: 960 * 2)
        for f in 0 ..< frames {
            let inp = state.input(script, f)
            sink.events = []
            sink.hiresCalls = []
            drv.frame(inp)
            for h in sink.hiresCalls {
                synthHires = h
                lines.append("\(f) hires \(h ? 1 : 0)")
            }
            for ev in sink.events { lines.append("\(f) snd \(describe(ev))") }
            synth.setHires(synthHires)
            for ev in sink.events { synth.handleEvent(ev) }
            for i in 0 ..< 960 {
                let (l, r) = synth.nextStereoSample(48_000.0)
                samples[i * 2] = l.bitPattern
                samples[i * 2 + 1] = r.bitPattern
            }
            let g = drv.game
            let c = g.counters
            let fb = drv.showingHiRes ? fnvWords(drv.fbHi, HIRES_W * HIRES_H) : fnvWords(drv.fbLo, WIN_W * WIN_H)
            if let cb = onFrame {
                if drv.showingHiRes { cb(f, drv.fbHi, HIRES_W, HIRES_H, drv.strip, drv.stripHover) } else { cb(f, drv.fbLo, WIN_W, WIN_H, drv.strip, drv.stripHover) }
            }
            lines.append("\(f) \(describe(g.mode)) C\(g.currentScreen) S\(g.score) H\(g.hiScore) V\(g.lives) "
                + "X\(g.viewX) Y\(g.viewY) R\(g.reptonSprite) "
                + "K\(c.diamonds),\(c.earth),\(c.monsters),\(c.puzzlePieces),\(c.transporters) F\(g.saveFlash) "
                + "fb=\(hex64(fb)) a=\(hex64(fnvWords(samples, 1920)))")
        }
        return lines
    }
}

func describe(_ m: R2Mode) -> String {
    switch m {
    case .status: return "Status"
    case .playing: return "Playing"
    case let .dying(s, w): return "Dying:\(s):\(w)"
    case let .miniMap(p): return "MiniMap:\(p)"
    case .completed: return "Completed"
    }
}
