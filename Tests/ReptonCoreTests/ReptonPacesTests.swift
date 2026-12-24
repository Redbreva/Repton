import Foundation
import XCTest
@testable import ReptonCore

/// The Hi-Res walk: his back when he goes up the screen, his face when he comes down, and the steps always in order.
final class ReptonPacesTests: XCTestCase {
    private var home: URL!
    private var savedHome: String?

    override func setUpWithError() throws {
        savedHome = ProcessInfo.processInfo.environment["HOME"]
        home = FileManager.default.temporaryDirectory.appendingPathComponent("repton-paces-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        setenv("HOME", home.path, 1)
        AssetStore.root = PixarDioramaTests.repo.appendingPathComponent("assets")
    }

    override func tearDown() {
        if let savedHome { setenv("HOME", savedHome, 1) }
        try? FileManager.default.removeItem(at: home)
    }

    private func picture(_ name: String) -> [UInt32] {
        drawn(Sprite(RgbaImage.load("sprites/repton_\(name).png", preferPixar: true).scaled(192, 192)))
    }

    private func drawn(_ sprite: Sprite) -> [UInt32] {
        var fb = [UInt32](repeating: 0, count: HIRES_W * HIRES_GAME_H)
        sprite.blitClipped(&fb, 0, 0, ClipRect(x0: 0, y0: 0, x1: 192, y1: 192))
        return fb
    }

    func testEachWayHasItsOwnPicturesInOrder() throws {
        let paces = ReptonPaces(), game = ReptonGame()
        // Two tiles to a step; walking left or up, the position falls and the steps must still run forwards
        for (pose, dx, dy, way) in [(0, 0, 1, "up"), (0, 0, -1, "down"), (6, -1, 0, "left"), (2, 1, 0, "right")] {
            game.reptonPose = pose
            game.horizDir = Int8(dx); game.vertDir = Int8(dy); game.lastVertDir = Int8(dy == 0 ? -1 : dy)
            var seen: [Int] = []
            let names = (1 ... 4).map { picture("walk_\(way)_\($0)") }
            for step in 0 ..< 8 {
                game.viewX = UInt8(40 + dx * 2 * step); game.viewY = UInt8(40 - dy * 2 * step)
                let shown = drawn(try XCTUnwrap(paces.sprite(game)))
                seen.append(try XCTUnwrap(names.firstIndex(of: shown), "\(way) shows another way's picture"))
            }
            for (a, b) in zip(seen, seen.dropFirst()) { XCTAssertEqual(b, (a + 1) & 3, "\(way) steps out of order: \(seen)") }
            game.horizDir = 0; game.vertDir = 0
            let still = ["up": "stand_away", "down": "stand", "left": "stand_look_left", "right": "stand_look_right"][way]!
            XCTAssertEqual(drawn(try XCTUnwrap(paces.sprite(game))), picture(still), "standing after \(way)")
        }
        game.reptonPose = 13
        XCTAssertNil(paces.sprite(game), "explosions are not walks")
    }
}
