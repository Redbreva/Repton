// repton-trace <game> <script> <frames> [assets dir] [--fixes]: print the proof log for a script.
// It runs as v1.0 did; --fixes turns on Repton Two's 2.0 change (backing out when stuck).
// Run it with HOME set to an empty folder so no real saves are read or written.

import Foundation
import ReptonCore

let fixes = CommandLine.arguments.contains("--fixes")
let args = CommandLine.arguments.filter { $0 != "--fixes" }
guard args.count >= 4, let frames = Int(args[3]),
      let script = try? String(contentsOfFile: args[2], encoding: .utf8) else {
    FileHandle.standardError.write(Data("usage: repton-trace repton|repton2 <script> <frames> [assets dir]\n".utf8))
    exit(2)
}
AssetStore.root = URL(fileURLWithPath: args.count > 4 ? args[4] : "assets")
let lines: [String]
switch args[1] {
case "repton": lines = Trace.runRepton(script: script, frames: frames)
case "repton2": lines = Trace.runReptonTwo(script: script, frames: frames, fixes: fixes)
default:
    FileHandle.standardError.write(Data("unknown game \(args[1])\n".utf8))
    exit(2)
}
var out = lines.joined(separator: "\n")
out += "\n"
FileHandle.standardOutput.write(Data(out.utf8))
