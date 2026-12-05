// The proof that the Swift game matches v1.0: each script in Tests/TraceScripts is run frame by
// frame and its whole log (game state, picture hash, sound hash and every sound event) must have
// the line count and FNV-1a 64 hash of the log the Rust v1.0 trace harness printed for the same
// script. The pinned values come from the Rust logs, never from the Swift ones.
//
// Each run gets a fresh, empty HOME, so no real saves are read or written. A script with a
// <name>.home folder has it copied in as the saved files ("Repton" or "Repton Two" here, "BBC
// Repton" or "BBC Repton 2" for v1.0).

import Foundation
import XCTest
@testable import ReptonCore

final class TraceTests: XCTestCase {
    static let repo = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    static let scripts = repo.appendingPathComponent("Tests/TraceScripts")

    private var savedHome: String?
    private var tempHome: URL?

    override func setUpWithError() throws {
        savedHome = ProcessInfo.processInfo.environment["HOME"]
        let home = FileManager.default.temporaryDirectory
            .appendingPathComponent("repton-trace-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        tempHome = home
        setenv("HOME", home.path, 1)
        AssetStore.root = Self.repo.appendingPathComponent("assets")
    }

    override func tearDownWithError() throws {
        if let h = savedHome { setenv("HOME", h, 1) }
        if let t = tempHome { try? FileManager.default.removeItem(at: t) }
    }

    @discardableResult
    func check(_ name: String, frames: Int, lines expectedLines: Int, hash expectedHash: UInt64,
               two: Bool = false, fixes: Bool = false) throws -> [String] {
        let seed = Self.scripts.appendingPathComponent("\(name).home")
        if FileManager.default.fileExists(atPath: seed.path), let home = tempHome {
            let dest = home.appendingPathComponent("Library/Application Support/\(two ? "Repton Two" : "Repton")")
            try FileManager.default.createDirectory(at: dest.deletingLastPathComponent(),
                                                    withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: seed, to: dest)
        }
        let script = try String(contentsOf: Self.scripts.appendingPathComponent("\(name).txt"), encoding: .utf8)
        let lines = two ? Trace.runReptonTwo(script: script, frames: frames, fixes: fixes)
            : Trace.runRepton(script: script, frames: frames)
        XCTAssertEqual(lines.count, expectedLines, "\(name): line count")
        XCTAssertEqual(String(fnvLines(lines), radix: 16), String(expectedHash, radix: 16), "\(name): log hash")
        return lines
    }

    /// Intro, dissolves, the level drawn in, play, the map, the Hi-Res picture and sounds.
    func testReptonSmoke() throws {
        try check("smoke", frames: 1200, lines: 1430, hash: 0x2cb60422434a3437)
    }

    /// Repton 1 played by a seeded random walk: deaths, the map, passwords, screens A and D.
    func testReptonWalkR1() throws {
        try check("walk_r1", frames: 14000, lines: 15837, hash: 0x53c898388b681dae)
    }

    /// Repton 3 (Prelude, then Toccata) in Hi-Res, played by a seeded random walk.
    func testReptonWalkR3() throws {
        try check("walk_r3", frames: 11000, lines: 12236, hash: 0xcb29c5f107d3b702)
    }

    /// A home-made pack in packs/ played to the end: keys, safes, transporters, crowns, time
    /// capsules, timebombs, spirits and cages, fungus, eggs and rocks, in both pictures.
    func testReptonCustomPack() throws {
        try check("custom", frames: 4150, lines: 4746, hash: 0x4868062b369e6ba2)
    }

    /// Saved progress: sound and music keys, the key strip, the password screen by keys and mouse,
    /// paste, game over, name entry and the table, restart, both controller kinds, then Hi-Res.
    func testReptonMenusAndControls() throws {
        try check("ui", frames: 5100, lines: 5567, hash: 0x78f78560f0ad1865)
    }

    /// Standing still until the time runs out, with the Hi-Res picture on for the end.
    func testReptonOutOfTime() throws {
        try check("idle", frames: 12700, lines: 15959, hash: 0x2acdd47f6e8e8d3a)
    }

    // MARK: - Repton Two

    /// Play on screen A, the map through the screens, the Hi-Res picture.
    func testReptonTwoSmoke() throws {
        try check("r2_smoke", frames: 1200, lines: 1355, hash: 0xa9281eaaba85dfe0, two: true)
    }

    /// Random walks (gen_r2.py): screen A in a new world, then saved worlds on B, D, G, H and P,
    /// with rocks, eggs, monsters, spirits, cages, meteors, deaths, the map and Hi-Res spells.
    func testReptonTwoWalkA() throws {
        try check("r2_walk_a", frames: 15000, lines: 17196, hash: 0x6e593e2dae56bacc, two: true)
    }

    func testReptonTwoWalkB() throws {
        try check("r2_walk_b", frames: 12000, lines: 13783, hash: 0x6a42b38d3df76007, two: true)
    }

    func testReptonTwoWalkD() throws {
        try check("r2_walk_d", frames: 12000, lines: 13840, hash: 0x2e266cf1730b70e0, two: true)
    }

    func testReptonTwoWalkG() throws {
        try check("r2_walk_g", frames: 12000, lines: 13862, hash: 0xcfff249dc33c13ce, two: true)
    }

    func testReptonTwoWalkH() throws {
        try check("r2_walk_h", frames: 12000, lines: 13724, hash: 0xab157b24e8470872, two: true)
    }

    func testReptonTwoWalkP() throws {
        try check("r2_walk_p", frames: 12000, lines: 13519, hash: 0x87d8ec8c8e7a6c0d, two: true)
    }

    /// Earth, a diamond, a key and safe, a jigsaw piece, an egg hatching, a monster crushed.
    func testReptonTwoCorridor() throws {
        try check("r2_corridor", frames: 700, lines: 783, hash: 0xae10e98332b133ba, two: true)
    }

    /// A transporter to another screen, the map through the screens seen, a death there.
    func testReptonTwoTransporter() throws {
        try check("r2_transport", frames: 900, lines: 992, hash: 0x8d0a20327ff99b54, two: true)
    }

    /// The last life lost, so a new world; restart by F8 and R.
    func testReptonTwoGameOver() throws {
        try check("r2_gameover", frames: 450, lines: 496, hash: 0xa893bb9c614ef98f, two: true)
    }

    /// The status trigger, the finish and end screen, the keys, key strip, saving, controllers.
    func testReptonTwoMenusAndControls() throws {
        try check("r2_ui", frames: 2400, lines: 2565, hash: 0xb0ad1ac2346e75f4, two: true)
    }

    /// A rock drops in front of Repton between tiles, as v1.0 ran it: he is stuck for good.
    func testReptonTwoStuckAsV1() throws {
        try check("r2_stuck", frames: 300, lines: 351, hash: 0xa2393b45b50d8935, two: true)
    }

    /// The same with 2.0's change: RIGHT walks him back out. These pinned values are the Swift
    /// log's, since v1.0 cannot do this; the log must match v1.0's up to frame 110 (the first
    /// frame RIGHT is held), so the change does nothing before he is stuck and asked to back out.
    func testReptonTwoStuckBacksOut() throws {
        let fixed = try check("r2_stuck", frames: 300, lines: 351, hash: 0xd8ef01888fcbaa53, two: true, fixes: true)
        setenv("HOME", tempHome!.path, 1)
        try? FileManager.default.removeItem(at: tempHome!.appendingPathComponent("Library"))
        let v1 = try check("r2_stuck", frames: 300, lines: 351, hash: 0xa2393b45b50d8935, two: true)
        let before110 = { (ls: [String]) in ls.prefix { !$0.hasPrefix("110 ") } }
        XCTAssertEqual(before110(fixed).count, 129)
        XCTAssertEqual(Array(before110(fixed)), Array(before110(v1)))
        XCTAssertNotEqual(fixed[129], v1[129], "Repton should move at frame 110")
    }
}
