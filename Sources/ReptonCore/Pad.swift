// Game controllers (Xbox, DualSense, DualShock) through GameController.framework, turned into
// Repton's keys: D-pad or left stick to move (the stick smoothed and held for 3 frames), A/Cross =
// SPACE, B/Circle = RETURN, Y/Triangle = map, LB+RB or View/Share = ESCAPE. From src/pad.rs and
// src/gc_pad.rs (v1.0).

import GameController

public struct PadInput: Equatable {
    public var up = false, down = false, left = false, right = false
    public var spacePressed = false, returnPressed = false, escapePressed = false, mapPressed = false
    public var passwordPressed = false, restartPressed = false
    public var soundOnPressed = false, soundOffPressed = false, musicOnPressed = false, musicOffPressed = false
    public init() {}
}

public struct PadReading {
    public var isPlayStation = false
    public var stickX: Float = 0, stickY: Float = 0
    public var dpadUp = false, dpadDown = false, dpadLeft = false, dpadRight = false
    public var south = false, east = false, north = false
    public var leftShoulder = false, rightShoulder = false, start = false, select = false
    public init() {}

    /// The first connected extended gamepad, as gc_pad.rs read it.
    public static func current() -> PadReading? {
        for ctrl in GCController.controllers() {
            guard let pad = ctrl.extendedGamepad else { continue }
            let combined = "\(ctrl.vendorName ?? "") \(ctrl.productCategory)".lowercased()
            var r = PadReading()
            r.isPlayStation = ["dualshock", "dualsense", "playstation", "sony", "ps4", "ps5"].contains { combined.contains($0) }
            r.stickX = pad.leftThumbstick.xAxis.value
            r.stickY = pad.leftThumbstick.yAxis.value
            r.dpadUp = pad.dpad.up.isPressed
            r.dpadDown = pad.dpad.down.isPressed
            r.dpadLeft = pad.dpad.left.isPressed
            r.dpadRight = pad.dpad.right.isPressed
            r.south = pad.buttonA.isPressed
            r.east = pad.buttonB.isPressed
            r.north = pad.buttonY.isPressed
            r.leftShoulder = pad.leftShoulder.isPressed
            r.rightShoulder = pad.rightShoulder.isPressed
            r.start = pad.buttonMenu.isPressed
            r.select = pad.buttonOptions?.isPressed ?? false
            return r
        }
        return nil
    }
}

private let DEADZONE: Float = 0.40
private let AXIS_DOMINANCE: Float = 1.25
private let STICK_SMOOTHING: Float = 0.45
private let STICK_HOLD_FRAMES: UInt8 = 3

private enum StickDir { case none, up, down, left, right }

public final class Pad {
    public var connected = false
    public var useController = false
    public var style: PadStyle = .none
    private var prevSouth = false, prevEast = false, prevNorth = false, prevKillChord = false
    private var prevStart = false, prevSelect = false
    private var smoothX: Float = 0, smoothY: Float = 0
    private var pendingDir: StickDir = .none
    private var pendingFrames: UInt8 = 0
    /// Where readings come from: the real controller, or a script in tests.
    public var reader: () -> PadReading? = { PadReading.current() }

    public init(reader: (() -> PadReading?)? = nil) {
        if let reader { self.reader = reader }
        if let r = self.reader() {
            connected = true
            useController = true
            style = r.isPlayStation ? .playStation : .xbox
        }
    }

    public func activeStyle() -> PadStyle { connected && useController ? style : .none }

    public func toggleMode() { useController = connected ? !useController : false }

    public func poll(inGame: Bool, onPassword: Bool) -> PadInput? {
        let reading = reader()
        let nowConnected = reading != nil
        if nowConnected != connected {
            connected = nowConnected
            useController = nowConnected
        }
        guard let r = reading else {
            style = .none
            prevSouth = false; prevEast = false; prevNorth = false
            prevKillChord = false; prevStart = false; prevSelect = false
            return nil
        }
        style = r.isPlayStation ? .playStation : .xbox
        let killChord = r.leftShoulder && r.rightShoulder
        let southEdge = r.south && !prevSouth
        let eastEdge = r.east && !prevEast
        let northEdge = r.north && !prevNorth
        let killChordEdge = killChord && !prevKillChord
        let startEdge = r.start && !prevStart
        let selectEdge = r.select && !prevSelect
        prevSouth = r.south; prevEast = r.east; prevNorth = r.north
        prevKillChord = killChord; prevStart = r.start; prevSelect = r.select
        if !useController { return nil }

        var up = r.dpadUp, down = r.dpadDown, left = r.dpadLeft, right = r.dpadRight
        smoothX += (r.stickX - smoothX) * STICK_SMOOTHING
        smoothY += (r.stickY - smoothY) * STICK_SMOOTHING
        if !up && !down && !left && !right {
            let ax = abs(smoothX), ay = abs(smoothY)
            let desired: StickDir
            if ay >= DEADZONE && ay >= ax * AXIS_DOMINANCE {
                desired = smoothY > 0 ? .up : .down
            } else if ax >= DEADZONE && ax >= ay * AXIS_DOMINANCE {
                desired = smoothX < 0 ? .left : .right
            } else {
                desired = .none
            }
            if desired == .none {
                pendingDir = .none
                pendingFrames = 0
            } else if desired == pendingDir {
                pendingFrames = pendingFrames == 255 ? 255 : pendingFrames + 1
            } else {
                pendingDir = desired
                pendingFrames = 1
            }
            if pendingFrames >= STICK_HOLD_FRAMES {
                switch pendingDir {
                case .up: up = true
                case .down: down = true
                case .left: left = true
                case .right: right = true
                case .none: break
                }
            }
        } else {
            pendingDir = .none
            pendingFrames = 0
        }
        var p = PadInput()
        p.up = up; p.down = down; p.left = left; p.right = right
        p.spacePressed = southEdge || (!inGame && !onPassword && startEdge)
        p.returnPressed = (!onPassword && eastEdge) || (inGame && startEdge)
        p.escapePressed = killChordEdge || selectEdge || (onPassword && eastEdge)
        p.mapPressed = northEdge
        return p
    }
}
