// A small PNG reader for the Hi-Res pictures: 8-bit RGBA or RGB, not interlaced (every PNG the
// game ships is 8-bit RGBA). It gives the same bytes as v1.0's png crate: the raw pixels after
// inflating and unfiltering, with no colour management.

import Compression
import Foundation

struct RgbaImage {
    var w: Int
    var h: Int
    /// 4 bytes a pixel, straight (not premultiplied) alpha.
    var px: [UInt8]

    static func decodePNG(_ d: [UInt8]) -> RgbaImage? {
        guard d.count > 33, d[0 ..< 8].elementsEqual([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) else { return nil }
        func be32(_ i: Int) -> Int { Int(d[i]) << 24 | Int(d[i + 1]) << 16 | Int(d[i + 2]) << 8 | Int(d[i + 3]) }
        var i = 8
        var w = 0, h = 0, depth = 0, colour = 0, interlace = 0
        var idat: [UInt8] = []
        while i + 8 <= d.count {
            let len = be32(i)
            let type = String(decoding: d[i + 4 ..< i + 8], as: UTF8.self)
            let body = i + 8
            guard body + len <= d.count else { return nil }
            switch type {
            case "IHDR":
                w = be32(body)
                h = be32(body + 4)
                depth = Int(d[body + 8])
                colour = Int(d[body + 9])
                interlace = Int(d[body + 12])
            case "IDAT": idat.append(contentsOf: d[body ..< body + len])
            default: break
            }
            if type == "IEND" { break }
            i = body + len + 4
        }
        guard depth == 8, interlace == 0, colour == 6 || colour == 2, w > 0, h > 0, idat.count > 2 else { return nil }
        let bpp = colour == 6 ? 4 : 3
        let stride = w * bpp
        let rawSize = h * (stride + 1)
        var raw = [UInt8](repeating: 0, count: rawSize)
        // zlib stream: skip the 2-byte header; COMPRESSION_ZLIB is raw deflate.
        let n = idat.withUnsafeBufferPointer { src in
            raw.withUnsafeMutableBufferPointer { dst in
                compression_decode_buffer(dst.baseAddress!, rawSize, src.baseAddress! + 2, src.count - 2, nil, COMPRESSION_ZLIB)
            }
        }
        guard n == rawSize else { return nil }
        var out = [UInt8](repeating: 0, count: h * stride)
        var prev = [UInt8](repeating: 0, count: stride)
        for y in 0 ..< h {
            let f = raw[y * (stride + 1)]
            let rs = y * (stride + 1) + 1
            var cur = [UInt8](raw[rs ..< rs + stride])
            for x in 0 ..< stride {
                let a: Int = x >= bpp ? Int(cur[x - bpp]) : 0
                let b = Int(prev[x])
                let c: Int = x >= bpp ? Int(prev[x - bpp]) : 0
                let v = Int(cur[x])
                switch f {
                case 0: break
                case 1: cur[x] = UInt8((v + a) & 0xFF)
                case 2: cur[x] = UInt8((v + b) & 0xFF)
                case 3: cur[x] = UInt8((v + (a + b) / 2) & 0xFF)
                case 4:
                    let p = a + b - c
                    let pa = abs(p - a), pb = abs(p - b), pc = abs(p - c)
                    let pr = pa <= pb && pa <= pc ? a : pb <= pc ? b : c
                    cur[x] = UInt8((v + pr) & 0xFF)
                default: return nil
                }
            }
            out.replaceSubrange(y * stride ..< (y + 1) * stride, with: cur)
            prev = cur
        }
        if bpp == 4 { return RgbaImage(w: w, h: h, px: out) }
        var rgba = [UInt8](repeating: 255, count: w * h * 4)
        for p in 0 ..< w * h {
            rgba[p * 4] = out[p * 3]
            rgba[p * 4 + 1] = out[p * 3 + 1]
            rgba[p * 4 + 2] = out[p * 3 + 2]
        }
        return RgbaImage(w: w, h: h, px: rgba)
    }

    static func load(_ relPath: String, preferPixar: Bool = false) -> RgbaImage {
        if preferPixar, relPath.hasPrefix("sprites/") {
            let filename = String(relPath.dropFirst("sprites/".count))
            if let pixarData = AssetStore.tryBytes("sprites/pixar/\(filename)"),
               let img = decodePNG(pixarData) {
                return img
            }
        }
        guard let img = decodePNG(AssetStore.bytes(relPath)) else { fatalError("Bad picture assets/\(relPath)") }
        return img
    }

    /// Bilinear resize, as v1.0's RgbaImage::scaled (f64, pixel centres, rounded).
    func scaled(_ dw: Int, _ dh: Int) -> RgbaImage {
        if w == dw && h == dh { return self }
        var out = [UInt8](repeating: 0, count: dw * dh * 4)
        let sxScale = Double(w) / Double(max(dw, 1))
        let syScale = Double(h) / Double(max(dh, 1))
        for y in 0 ..< dh {
            let fy = (Double(y) + 0.5) * syScale - 0.5
            let y0 = min(max(Int(fy.rounded(.down)), 0), h - 1)
            let y1 = min(y0 + 1, h - 1)
            let ty = min(max(fy - Double(y0), 0.0), 1.0)
            for x in 0 ..< dw {
                let fx = (Double(x) + 0.5) * sxScale - 0.5
                let x0 = min(max(Int(fx.rounded(.down)), 0), w - 1)
                let x1 = min(x0 + 1, w - 1)
                let tx = min(max(fx - Double(x0), 0.0), 1.0)
                let i00 = (y0 * w + x0) * 4, i10 = (y0 * w + x1) * 4
                let i01 = (y1 * w + x0) * 4, i11 = (y1 * w + x1) * 4
                let o = (y * dw + x) * 4
                for ch in 0 ..< 4 {
                    let a = Double(px[i00 + ch]) * (1.0 - tx) + Double(px[i10 + ch]) * tx
                    let b = Double(px[i01 + ch]) * (1.0 - tx) + Double(px[i11 + ch]) * tx
                    out[o + ch] = UInt8(min(max((a * (1.0 - ty) + b * ty).rounded(), 0.0), 255.0))
                }
            }
        }
        return RgbaImage(w: dw, h: dh, px: out)
    }

    /// Shift the terracotta wall reds toward the screen's colour (4 blue, 5 magenta, 6 cyan).
    func tintedForLevelColour(_ phys: UInt8) -> RgbaImage {
        if phys == 1 { return self }
        var o = self
        for p in 0 ..< w * h {
            let k = p * 4
            if o.px[k + 3] == 0 { continue }
            let r = Int32(o.px[k]), g = Int32(o.px[k + 1]), b = Int32(o.px[k + 2])
            if r > 110 && r - g > 55 && r - b > 65 {
                let lum = r
                func c(_ v: Int32) -> UInt8 { UInt8(min(max(v, 0), 255)) }
                switch phys {
                case 4:
                    o.px[k] = c(g * 7 / 10); o.px[k + 1] = c(g + 48); o.px[k + 2] = c(lum)
                case 5:
                    o.px[k] = c(lum * 9 / 10); o.px[k + 1] = c(g * 8 / 10); o.px[k + 2] = c(lum * 95 / 100)
                case 6:
                    o.px[k] = c(g * 7 / 10); o.px[k + 1] = c(lum * 85 / 100); o.px[k + 2] = c(lum * 92 / 100)
                default: break
                }
            }
        }
        return o
    }
}
