// The game files v1.0 built into the binary (the Repton 3 packs, Repton Two's data, the Hi-Res
// pictures). Swift reads them from the app's Resources/assets folder, or from the repo's assets/
// folder in the tests and the trace.

import Foundation

public enum AssetStore {
    /// Set by the app (Bundle.main) or the trace (the repo's assets/ folder).
    public static var root: URL = Bundle.main.resourceURL?.appendingPathComponent("assets")
        ?? URL(fileURLWithPath: "assets")

    public static func tryBytes(_ relPath: String) -> [UInt8]? {
        guard let d = FileManager.default.contents(atPath: root.appendingPathComponent(relPath).path) else {
            return nil
        }
        return [UInt8](d)
    }

    public static func bytes(_ relPath: String) -> [UInt8] {
        guard let data = tryBytes(relPath) else {
            fatalError("Missing game file assets/\(relPath)")
        }
        return data
    }
}
