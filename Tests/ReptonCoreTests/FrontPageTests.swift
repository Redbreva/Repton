import XCTest
@testable import ReptonCore
@testable import ReptonShell

/// The title page in front of the status page: which keys it keeps, and what the game behind it does with the rest.
final class FrontPageTests: XCTestCase {
    override func setUp() {
        AssetStore.root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("assets")
    }

    private func make(_ two: Bool) -> GameDriver {
        let pad = Pad(reader: { nil })
        return two ? ReptonTwoDriver(audio: NoSound(), pad: pad, pixarDiorama: true) : ReptonDriver(audio: NoSound(), pad: pad, pixarDiorama: true)
    }

    private func press(_ keys: Key...) -> FrameInput {
        var i = FrameInput()
        i.pressed = keys
        return i
    }

    func testTheDemoIsPlayingFromTheStartAndCarriesOn() {
        for two in [false, true] {
            let driver = make(two), front = FrontPage(for: driver) { self.make(two) }
            XCTAssertTrue(front.demo.isPlaying)
            var played = 0
            for _ in 0 ..< 6000 {
                front.step(hires: false)
                if front.demo.isPlaying { played += 1 }
            }
            XCTAssertGreaterThan(played, 3000, "two: \(two)")
            XCTAssertTrue(driver.onStatusScreen, "the game behind has not moved")
        }
    }

    func testSpaceStartsTheGameBehind() {
        for two in [false, true] {
            let driver = make(two), front = FrontPage(for: driver) { self.make(two) }
            var i = press(.space)
            XCTAssertTrue(front.take(&i, clicked: nil))
            driver.frame(i)
            XCTAssertFalse(driver.onStatusScreen)
        }
    }

    func testTheInformationPagesOpenAndCloseWithoutTouchingTheGame() {
        for two in [false, true] {
            let driver = make(two), front = FrontPage(for: driver) { self.make(two) }
            var i = press(.f7)
            XCTAssertTrue(front.take(&i, clicked: nil))
            XCTAssertEqual(front.page, .controls)
            XCTAssertTrue(i.pressed.isEmpty)
            i = press(.f8)
            _ = front.take(&i, clicked: nil)
            XCTAssertEqual(front.page, .briefing)
            i = press(.escape)
            _ = front.take(&i, clicked: nil)
            XCTAssertEqual(front.page, .title)
            i = FrameInput()
            i.mouse = (0, 0)
            XCTAssertTrue(front.take(&i, clicked: 6))
            XCTAssertEqual(front.page, .controls)
            XCTAssertNil(i.mouse, "the click must not also restart the game or lose a life")
            i = press(.f2)
            XCTAssertFalse(front.take(&i, clicked: nil), "F2 leaves for the status page")
            XCTAssertTrue(i.pressed.isEmpty)
        }
    }

    func testTheDemoNeverWritesASave() {
        let front = FrontPage(for: make(false)) { self.make(false) }
        let before = ProgressData.load()
        for _ in 0 ..< 9000 { front.step(hires: false) }
        XCTAssertEqual(ProgressData.load().serialize(), before.serialize())
    }
}
