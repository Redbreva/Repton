import Foundation
import XCTest
@testable import ReptonCore

/// What the controller's rumble follows, in Repton, a Repton 3 pack and Repton Two: rocks landing in sight, eggs hatching, being caught
/// and the transporters.
final class JoltTests: XCTestCase {
    private final class Silent: SoundSink {
        func push(_ ev: SoundEvent) {}
        func setHires(_ enabled: Bool) {}
    }

    private var home: URL!
    private var savedHome: String?

    override func setUpWithError() throws {
        savedHome = ProcessInfo.processInfo.environment["HOME"]
        home = FileManager.default.temporaryDirectory.appendingPathComponent("repton-jolts-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        setenv("HOME", home.path, 1)
        AssetStore.root = PixarDioramaTests.repo.appendingPathComponent("assets")
    }

    override func tearDown() {
        if let savedHome { setenv("HOME", savedHome, 1) }
        try? FileManager.default.removeItem(at: home)
    }

    /// Repton stands at (4, 4) in solid earth but for a shaft to each side, with a rock over one and an egg over the other, and a rock that
    /// lands too far off to be seen.
    private func scene(earth: UInt8, empty: UInt8, rock: UInt8, egg: UInt8) -> [UInt8] {
        var map = [UInt8](repeating: earth, count: 1024)
        func put(_ x: Int, _ y: Int, _ what: UInt8) { map[y * 32 + x] = what }
        put(4, 4, empty)
        put(7, 2, rock); put(7, 3, empty); put(7, 4, empty)
        put(20, 2, rock); put(20, 3, empty); put(20, 4, empty); put(20, 5, empty); put(20, 6, empty)
        put(2, 2, egg); put(2, 3, empty); put(2, 4, empty)
        return map
    }

    /// The egg lands two squares off, and the rock three. The later games' monsters walk through earth, so they catch him too.
    private func check(_ felt: [Jolt], _ name: String, caught: Bool) {
        XCTAssertEqual(felt, [.thud(0.8), .hatch(0.8)] + (caught ? [.death] : []), name)
    }

    private func play(_ game: ReptonGame, _ map: [UInt8]) -> [Jolt] {
        game.map = map
        game.viewX = 2
        game.viewY = 2
        game.mode = .playing
        _ = game.takeJolt()
        var felt: [Jolt] = []
        for _ in 0 ..< 150 {
            game.tickVsync(InputState(), Silent())
            if let j = game.takeJolt() { felt.append(j) }
        }
        return felt
    }

    func testRepton() {
        let game = ReptonGame()
        check(play(game, scene(earth: OBJ_EARTH_1, empty: OBJ_EMPTY, rock: OBJ_ROCK, egg: OBJ_EGG)), "Repton", caught: false)
        game.beginKillRepton(Silent())
        XCTAssertEqual(game.takeJolt(), .death)
        XCTAssertNil(game.takeJolt(), "each is felt once")
    }

    func testRepton3() throws {
        let game = ReptonGame()
        game.packIdx = try XCTUnwrap(game.packs.indices.first { i in game.packIdx = i; return game.isRepton3 })
        game.loadLevel(0)
        game.r3.monsters = []; game.r3.spirits = []
        check(play(game, scene(earth: R3Obj.GROUND1, empty: R3Obj.EMPTY, rock: R3Obj.ROCK, egg: R3Obj.EGG)), "Repton 3", caught: true)
    }

    func testReptonTwo() throws {
        let game = Repton2Game()
        game.currentScreen = 1
        game.screens[1].tiles = scene(earth: R2Obj.earth1, empty: R2Obj.empty, rock: R2Obj.rock, egg: R2Obj.egg)
        game.screens[1].monsters = []; game.screens[1].spirits = []
        game.viewX = 2
        game.viewY = 2
        game.mode = .playing
        var felt: [Jolt] = []
        for _ in 0 ..< 150 {
            game.tickVsync(R2Input(), Silent())
            if let j = game.takeJolt() { felt.append(j) }
        }
        check(felt, "Repton Two", caught: true)

        let t = try XCTUnwrap(game.transporters.first)
        game.currentScreen = Int(t.srcScreen)
        game.useTransporter(Int(t.srcX), Int(t.srcY), Silent())
        XCTAssertEqual(game.takeJolt(), .transporter)
        var input = R2Input()
        input.escapePressed = true
        game.mode = .playing
        game.tickVsync(input, Silent())
        XCTAssertEqual(game.takeJolt(), .death)
    }

    func testTheStrongestIsFelt() {
        XCTAssertEqual(Jolt.stronger(.thud(0.4), .thud(0.8)), .thud(0.8))
        XCTAssertEqual(Jolt.stronger(.thud(0.8), .thud(0.4)), .thud(0.8))
        XCTAssertEqual(Jolt.stronger(.death, .hatch(1)), .death)
        XCTAssertNil(Jolt.nearness(9, 4, (4, 4)))
        XCTAssertEqual(Jolt.nearness(5, 5, (4, 4)), 1)
    }
}
