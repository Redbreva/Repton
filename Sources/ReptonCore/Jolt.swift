// Not in v1.0: what the controller's rumble follows. The games note these as they happen; nothing in them depends on one, and the
// traces don't show them.

/// Something to be felt through the controller as well as seen.
public enum Jolt: Equatable {
    /// A rock or an egg coming down near Repton, and a monster coming out of its egg: 1 right beside him, less further off
    case thud(Float), hatch(Float)
    case transporter
    case death

    /// Which is felt when two come at once
    private var weight: Float {
        switch self {
        case .thud(let near): return near
        case .hatch(let near): return 1 + near
        case .transporter: return 3
        case .death: return 4
        }
    }

    static func stronger(_ a: Jolt?, _ b: Jolt) -> Jolt { a.map { $0.weight > b.weight ? $0 : b } ?? b }

    /// How near one square of the map is to another, or nil if it is further than the picture shows.
    static func nearness(_ x: Int, _ y: Int, _ to: (Int, Int)) -> Float? {
        let away = max(abs(x - to.0), abs(y - to.1))
        return away > 4 ? nil : 1 - Float(max(away - 1, 0)) * 0.2
    }
}

extension ReptonGame {
    func feel(_ new: Jolt) { jolt = Jolt.stronger(jolt, new) }
    /// The strongest since this was last asked, if there was one.
    public func takeJolt() -> Jolt? {
        defer { jolt = nil }
        return jolt
    }
    func feelThud(_ x: Int, _ y: Int) { if let near = Jolt.nearness(x, y, reptonMapPos()) { feel(.thud(near)) } }
    func feelHatch(_ x: Int, _ y: Int) { if let near = Jolt.nearness(x, y, reptonMapPos()) { feel(.hatch(near)) } }
}

extension Repton2Game {
    func feel(_ new: Jolt) { jolt = Jolt.stronger(jolt, new) }
    /// The strongest since this was last asked, if there was one.
    public func takeJolt() -> Jolt? {
        defer { jolt = nil }
        return jolt
    }
    func feelThud(_ x: Int, _ y: Int) { if let near = Jolt.nearness(x, y, reptonMapPos()) { feel(.thud(near)) } }
    func feelHatch(_ x: Int, _ y: Int) { if let near = Jolt.nearness(x, y, reptonMapPos()) { feel(.hatch(near)) } }
}
