// Where the games keep their saves and Repton 3 packs: "~/Library/Application Support/Repton"
// and ".../Repton Two". v1.0 used "BBC Repton" and "BBC Repton 2"; on first launch the apps copy
// those files across if the new folder is empty, and leave the old folders as they were.

import Foundation

public enum SaveLocation {
    /// The folder under Application Support, found through $HOME as v1.0 did.
    public static func folder(_ name: String) -> URL? {
        guard let h = getenv("HOME") else { return nil }
        return URL(fileURLWithPath: String(cString: h)).appendingPathComponent("Library/Application Support")
            .appendingPathComponent(name, isDirectory: true)
    }

    public static var repton: URL? { folder("Repton") }
    public static var reptonTwo: URL? { folder("Repton Two") }

    /// Copy the v1.0 save folder's contents into the new one, once: only when the new folder is
    /// missing or empty and the old one exists. The old folder is never changed.
    @discardableResult
    public static func migrate(from oldName: String, to newName: String) -> Bool {
        guard let old = folder(oldName), let new = folder(newName) else { return false }
        let fm = FileManager.default
        var isDir: ObjCBool = false
        guard fm.fileExists(atPath: old.path, isDirectory: &isDir), isDir.boolValue else { return false }
        let existing = (try? fm.contentsOfDirectory(atPath: new.path)) ?? []
        if existing.contains(where: { $0 != ".DS_Store" }) { return false }
        guard let items = try? fm.contentsOfDirectory(atPath: old.path) else { return false }
        do {
            try fm.createDirectory(at: new, withIntermediateDirectories: true)
            for item in items where item != ".DS_Store" {
                try fm.copyItem(at: old.appendingPathComponent(item), to: new.appendingPathComponent(item))
            }
            return true
        } catch {
            return false
        }
    }
}
