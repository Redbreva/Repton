// Saved progress for Repton: completed and unlocked screens (Repton 1 and each Repton 3 pack) and
// the 8-entry high score table, in progress.txt. From src/progress.rs (v1.0); the folder is now
// "Repton" (see SaveLocation).

import Foundation

public let NUM_LEVELS = 12

public func defaultHighScores() -> [(UInt32, String)] {
    (0 ..< 8).map { i in (UInt32(8 - i) * 1000, "* Superior Software *") }
}

/// Rust's `u16::from_str_radix(s.trim_start_matches("0x"), 16)`.
private func parseHex16(_ s: Substring) -> UInt16? {
    var t = s
    while t.hasPrefix("0x") { t = t.dropFirst(2) }
    if t.hasPrefix("-") { return nil }
    return UInt16(t, radix: 16)
}

private func hex4(_ v: UInt16) -> String {
    let h = String(v, radix: 16, uppercase: true)
    return String(repeating: "0", count: max(0, 4 - h.count)) + h
}

/// Rust's `str::trim` (Unicode White_Space).
func rustTrim<S: StringProtocol>(_ s: S) -> Substring {
    let scalars = s.unicodeScalars
    var lo = scalars.startIndex, hi = scalars.endIndex
    while lo < hi, scalars[lo].properties.isWhitespace { lo = scalars.index(after: lo) }
    while hi > lo, scalars[scalars.index(before: hi)].properties.isWhitespace { hi = scalars.index(before: hi) }
    return Substring(String(String.UnicodeScalarView(scalars[lo ..< hi])))
}

/// Rust's `str::lines`: split on "\n", drop one trailing "\r" per line, no final empty line.
func rustLines(_ text: String) -> [Substring] {
    var parts = text.split(separator: "\n", omittingEmptySubsequences: false)
    if let last = parts.last, last.isEmpty { parts.removeLast() }
    return parts.map { $0.hasSuffix("\r") ? $0.dropLast() : $0 }
}

private func takeScalars<S: StringProtocol>(_ s: S, _ n: Int) -> String {
    var out = String.UnicodeScalarView()
    out.append(contentsOf: s.unicodeScalars.prefix(n))
    return String(out)
}

public struct ProgressData: Equatable {
    public var completedMask: UInt16 = 0
    public var unlockedMask: UInt16 = 1
    /// pack id -> (completed mask, unlocked mask); kept sorted by id when written, as v1.0's BTreeMap.
    public var packProgress: [String: (UInt16, UInt16)] = [:]
    public var highScores: [(UInt32, String)] = defaultHighScores()

    public init() {}

    public static func == (a: ProgressData, b: ProgressData) -> Bool {
        a.completedMask == b.completedMask && a.unlockedMask == b.unlockedMask
            && a.packProgress.count == b.packProgress.count
            && a.packProgress.allSatisfy { k, v in b.packProgress[k].map { $0 == v } ?? false }
            && a.highScores.count == b.highScores.count
            && zip(a.highScores, b.highScores).allSatisfy { $0 == $1 }
    }

    public static var saveFile: URL? { SaveLocation.repton?.appendingPathComponent("progress.txt") }

    public static func load() -> ProgressData {
        guard let url = saveFile, let data = FileManager.default.contents(atPath: url.path),
              let text = String(data: data, encoding: .utf8) else { return ProgressData() }
        return parse(text)
    }

    public func save() {
        guard let url = Self.saveFile else { return }
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let tmp = url.deletingPathExtension().appendingPathExtension("tmp")
        do {
            try Data(serialize().utf8).write(to: tmp)
            _ = rename(tmp.path, url.path)
        } catch {}
    }

    public static func parse(_ text: String) -> ProgressData {
        var completed: UInt16 = 0
        var unlocked: UInt16 = 1
        var packs: [String: (UInt16, UInt16)] = [:]
        var scores: [(UInt32, String)] = []
        for raw in rustLines(text) {
            let line = rustTrim(raw)
            if line.hasPrefix("completed=") {
                if let v = parseHex16(line.dropFirst(10)) { completed = v & 0x0FFF }
            } else if line.hasPrefix("unlocked=") {
                if let v = parseHex16(line.dropFirst(9)) { unlocked = (v & 0x0FFF) | 1 }
            } else if line.hasPrefix("pack=") {
                let parts = line.dropFirst(5).split(separator: "|", omittingEmptySubsequences: false)
                if parts.count >= 3 {
                    let id = String(rustTrim(parts[0]))
                    if !id.isEmpty && id != "repton1",
                       let c = parseHex16(rustTrim(parts[1])), let u = parseHex16(rustTrim(parts[2])) {
                        packs[id] = (c, u | c | 1)
                    }
                }
            } else if line.hasPrefix("score=") {
                let rest = line.dropFirst(6)
                if let bar = rest.firstIndex(of: "|") {
                    let scStr = rustTrim(rest[..<bar])
                    if !scStr.hasPrefix("-"), let sc = UInt32(scStr) {
                        scores.append((min(sc, 999_999), takeScalars(rest[rest.index(after: bar)...], 22)))
                    }
                }
            }
        }
        unlocked |= completed | 1
        var p = ProgressData()
        p.completedMask = completed
        p.unlockedMask = unlocked
        p.packProgress = packs
        if scores.count == 8 {
            // Stable sort, highest first (Rust's sort_by_key with Reverse).
            p.highScores = scores.enumerated().sorted { a, b in
                a.element.0 != b.element.0 ? a.element.0 > b.element.0 : a.offset < b.offset
            }.map { $0.element }
        } else {
            p.highScores = defaultHighScores()
        }
        return p
    }

    public func serialize() -> String {
        var out = "completed=0x\(hex4(completedMask & 0x0FFF))\n"
        out += "unlocked=0x\(hex4((unlockedMask & 0x0FFF) | 1))\n"
        for id in packProgress.keys.sorted(by: { Array($0.utf8).lexicographicallyPrecedes(Array($1.utf8)) }) {
            let (c, u) = packProgress[id]!
            if !id.isEmpty && id != "repton1" {
                out += "pack=\(id)|0x\(hex4(c))|0x\(hex4(u | c | 1))\n"
            }
        }
        for (sc, name) in highScores.prefix(8) {
            var safe = String.UnicodeScalarView()
            safe.append(contentsOf: name.unicodeScalars.filter { $0 != "\n" && $0 != "\r" && $0 != "|" }.prefix(22))
            out += "score=\(sc)|\(String(safe))\n"
        }
        return out
    }

    private func masks(_ packId: String) -> (UInt16, UInt16) {
        if packId == "repton1" { return (completedMask, unlockedMask | 1) }
        if let (c, u) = packProgress[packId] { return (c, u | c | 1) }
        return (0, 1)
    }

    public func isCompletedIn(_ packId: String, _ lvl: Int, _ numLevels: Int) -> Bool {
        let (c, _) = masks(packId)
        return lvl < numLevels && lvl < 16 && (c & (1 << UInt16(lvl))) != 0
    }

    public func isUnlockedIn(_ packId: String, _ lvl: Int, _ numLevels: Int) -> Bool {
        let (_, u) = masks(packId)
        return lvl < numLevels && lvl < 16 && ((u | 1) & (1 << UInt16(lvl))) != 0
    }

    @discardableResult
    public mutating func markUnlockedIn(_ packId: String, _ lvl: Int, _ numLevels: Int) -> Bool {
        if lvl >= numLevels || lvl >= 16 { return false }
        let bit: UInt16 = 1 << UInt16(lvl)
        if packId == "repton1" {
            if unlockedMask & bit != 0 { return false }
            unlockedMask |= bit
            return true
        }
        var e = packProgress[packId] ?? (0, 1)
        if e.1 & bit != 0 { packProgress[packId] = e; return false }
        e.1 |= bit
        packProgress[packId] = e
        return true
    }

    @discardableResult
    public mutating func markCompletedIn(_ packId: String, _ lvl: Int, _ numLevels: Int) -> Bool {
        if lvl >= numLevels || lvl >= 16 { return false }
        let bit: UInt16 = 1 << UInt16(lvl)
        if packId == "repton1" {
            let pc = completedMask, pu = unlockedMask
            completedMask |= bit
            unlockedMask |= bit
            if lvl + 1 < numLevels { unlockedMask |= 1 << UInt16(lvl + 1) }
            return completedMask != pc || unlockedMask != pu
        }
        let prev = packProgress[packId] ?? (0, 1)
        var e = prev
        e.0 |= bit
        e.1 |= bit
        if lvl + 1 < numLevels && lvl + 1 < 16 { e.1 |= 1 << UInt16(lvl + 1) }
        packProgress[packId] = e
        return e != prev
    }

    public func firstUncompletedUnlockedIn(_ packId: String, _ numLevels: Int) -> Int {
        for lvl in 0 ..< max(numLevels, 0) where isUnlockedIn(packId, lvl, numLevels) && !isCompletedIn(packId, lvl, numLevels) {
            return lvl
        }
        return 0
    }

    public func stepUnlockedIn(_ packId: String, _ current: Int, _ delta: Int, _ numLevels: Int) -> Int {
        if numLevels == 0 { return 0 }
        var idx = current
        for _ in 0 ..< numLevels {
            idx = ((idx + delta) % numLevels + numLevels) % numLevels
            if isUnlockedIn(packId, idx, numLevels) { return idx }
        }
        return current
    }

    @discardableResult
    public mutating func markCompleted(_ lvl: Int) -> Bool { markCompletedIn("repton1", lvl, NUM_LEVELS) }
    public func firstUncompletedUnlocked() -> Int { firstUncompletedUnlockedIn("repton1", NUM_LEVELS) }
}
