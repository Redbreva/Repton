// repton-trace <game> <script> <frames> [assets dir] [--fixes] [--png FRAME:OUT.png ...]: print the
// proof log for a script. It runs as v1.0 did; --fixes turns on Repton Two's 2.0 change (backing
// out when stuck). Each --png saves the picture drawn on that frame (docs/make_gallery.sh uses it).
// Run it with HOME set to an empty folder so no real saves are read or written.

import BBCFrame
import CoreGraphics
import Foundation
import ImageIO
import ReptonCore
import ReptonShell

var fixes = false
var pixar = false
var shots: [Int: String] = [:]
var args: [String] = []
var it = CommandLine.arguments.makeIterator()
while let a = it.next() {
    if a == "--fixes" { fixes = true; continue }
    if a == "--pixar" { pixar = true; continue }
    if a == "--png", let spec = it.next(), let colon = spec.firstIndex(of: ":"), let f = Int(spec[..<colon]) {
        shots[f] = String(spec[spec.index(after: colon)...])
        continue
    }
    args.append(a)
}
// repton-trace --front repton|repton2 <folder>: the title page and its two pages of information.
if args.count >= 4, args[1] == "--front" {
    AssetStore.root = URL(fileURLWithPath: "assets")
    saveFrontPages(two: args[2] == "repton2", to: URL(fileURLWithPath: args[3]))
    exit(0)
}
guard args.count >= 4, let frames = Int(args[3]),
      let script = try? String(contentsOfFile: args[2], encoding: .utf8) else {
    FileHandle.standardError.write(Data(
        "usage: repton-trace repton|repton2 <script> <frames> [assets dir] [--fixes] [--png FRAME:OUT.png]\n".utf8))
    exit(2)
}
AssetStore.root = URL(fileURLWithPath: args.count > 4 ? args[4] : "assets")

/// Writes a 0x00RRGGBB picture as a PNG the shape of the app's window, with the app's key strip over the one in it.
func writePNG(_ px: [UInt32], _ w: Int, _ h: Int, _ strip: StripState, _ hover: Int?, _ path: String) {
    var bytes = [UInt8](repeating: 255, count: w * h * 4)
    for i in 0 ..< w * h {
        let v = px[i]
        bytes[i * 4] = UInt8((v >> 16) & 0xFF)
        bytes[i * 4 + 1] = UInt8((v >> 8) & 0xFF)
        bytes[i * 4 + 2] = UInt8(v & 0xFF)
    }
    let ctx = bytes.withUnsafeMutableBytes { buf in
        CGContext(data: buf.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)?.makeImage()
    }
    let page = CGContext(data: nil, width: 2048, height: 1664, bitsPerComponent: 8, bytesPerRow: 0,
                         space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
    if let ctx {
        page?.interpolationQuality = w > 1000 ? .high : .none
        page?.draw(ctx, in: CGRect(x: 0, y: 0, width: 2048, height: 1664))
    }
    if let keys = StripPicture().image(StripLook(keys: stripKeys(strip), hover: hover), width: 2048) {
        page?.draw(keys, in: CGRect(x: 0, y: 0, width: 2048, height: 128))
    }
    guard let img = page?.makeImage(),
          let dest = CGImageDestinationCreateWithURL(URL(fileURLWithPath: path) as CFURL, "public.png" as CFString, 1, nil)
    else {
        FileHandle.standardError.write(Data("cannot write \(path)\n".utf8))
        exit(1)
    }
    CGImageDestinationAddImage(dest, img, nil)
    CGImageDestinationFinalize(dest)
}

let hook: ((Int, [UInt32], Int, Int, StripState, Int?) -> Void)? = shots.isEmpty ? nil : { f, px, w, h, strip, hover in
    if let out = shots[f] { writePNG(px, w, h, strip, hover, out) }
}
let lines: [String]
switch args[1] {
case "repton": lines = Trace.runRepton(script: script, frames: frames, pixarDiorama: pixar, onFrame: hook)
case "repton2": lines = Trace.runReptonTwo(script: script, frames: frames, fixes: fixes, pixarDiorama: pixar, onFrame: hook)
default:
    FileHandle.standardError.write(Data("unknown game \(args[1])\n".utf8))
    exit(2)
}
var out = lines.joined(separator: "\n")
out += "\n"
FileHandle.standardOutput.write(Data(out.utf8))
