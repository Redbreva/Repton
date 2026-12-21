import Foundation
import XCTest
@testable import ReptonCore

final class PixarDioramaTests: XCTestCase {
    static let repo = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    static let scripts = repo.appendingPathComponent("Tests/TraceScripts")

    private var savedHome: String?
    private var tempHome: URL?

    override func setUpWithError() throws {
        savedHome = ProcessInfo.processInfo.environment["HOME"]
        let home = FileManager.default.temporaryDirectory
            .appendingPathComponent("repton-pixar-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
        tempHome = home
        setenv("HOME", home.path, 1)
        AssetStore.root = Self.repo.appendingPathComponent("assets")
    }

    override func tearDownWithError() throws {
        if let h = savedHome { setenv("HOME", h, 1) }
        if let t = tempHome { try? FileManager.default.removeItem(at: t) }
    }

    private func stateAndAudioOnly(_ lines: [String]) -> [String] {
        lines.map { line in
            if let r = line.range(of: " fb=") {
                let prefix = line[..<r.lowerBound]
                if let a = line.range(of: " a=") {
                    return String(prefix) + String(line[a.lowerBound...])
                }
                return String(prefix)
            }
            return line
        }
    }

    func testReptonPixarDioramaPreservesGameplayAndChangesHiResFrame() throws {
        let script = try String(contentsOf: Self.scripts.appendingPathComponent("smoke.txt"), encoding: .utf8)
        let legacy = Trace.runRepton(script: script, frames: 1200, pixarDiorama: false)

        try? FileManager.default.removeItem(at: tempHome!.appendingPathComponent("Library"))
        let pixar = Trace.runRepton(script: script, frames: 1200, pixarDiorama: true)

        XCTAssertEqual(pixar.count, legacy.count, "Repton line counts must match")
        XCTAssertEqual(stateAndAudioOnly(pixar), stateAndAudioOnly(legacy), "Repton gameplay state and audio must stay identical")
        XCTAssertNotEqual(pixar, legacy, "Repton Hi-Res Pixar Diorama frames must differ from legacy Hi-Res")
    }

    func testReptonTwoPixarDioramaPreservesGameplayAndChangesHiResFrame() throws {
        let seed = Self.scripts.appendingPathComponent("r2_smoke.home")
        if FileManager.default.fileExists(atPath: seed.path), let home = tempHome {
            let dest = home.appendingPathComponent("Library/Application Support/Repton Two")
            try FileManager.default.createDirectory(at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: seed, to: dest)
        }
        let script = try String(contentsOf: Self.scripts.appendingPathComponent("r2_smoke.txt"), encoding: .utf8)
        let legacy = Trace.runReptonTwo(script: script, frames: 1200, pixarDiorama: false)

        try? FileManager.default.removeItem(at: tempHome!.appendingPathComponent("Library"))
        if FileManager.default.fileExists(atPath: seed.path), let home = tempHome {
            let dest = home.appendingPathComponent("Library/Application Support/Repton Two")
            try FileManager.default.createDirectory(at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: seed, to: dest)
        }
        let pixar = Trace.runReptonTwo(script: script, frames: 1200, pixarDiorama: true)

        XCTAssertEqual(pixar.count, legacy.count, "Repton Two line counts must match")
        XCTAssertEqual(stateAndAudioOnly(pixar), stateAndAudioOnly(legacy), "Repton Two gameplay state and audio must stay identical")
        XCTAssertNotEqual(pixar, legacy, "Repton Two Hi-Res Pixar Diorama frames must differ from legacy Hi-Res")
    }
}
