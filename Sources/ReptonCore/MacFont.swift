// Hi-Res text: Avenir Next drawn by CoreText into an RGBA bitmap, then blended into the frame
// buffer, with an optional soft shadow. The same CoreText calls as src/mac_font.rs (v1.0), so the
// pixels match.

import CoreGraphics
import CoreText
import Foundation

public enum TextAlign { case left, center, right }

public struct TextStyle {
    public var size: Float
    public var bold: Bool
    public var rgb: UInt32
    public var align: TextAlign
    public var shadow: Bool
    public init(size: Float, bold: Bool, rgb: UInt32, align: TextAlign, shadow: Bool) {
        self.size = size; self.bold = bold; self.rgb = rgb; self.align = align; self.shadow = shadow
    }
}

private struct CachedLine {
    let w: Int, h: Int
    let rgba: [UInt8]
}

private struct CacheKey: Hashable {
    let text: String, size: UInt16, bold: Bool, rgb: UInt32
}

public final class MacFontRenderer {
    private var cache: [CacheKey: CachedLine] = [:]

    public init() {}

    public func drawText(_ fb: inout [UInt32], _ fbW: Int, _ fbH: Int, _ x: Int, _ y: Int, _ text: String, _ style: TextStyle) {
        if text.isEmpty { return }
        let key = CacheKey(text: text, size: UInt16(truncatingIfNeeded: Int((style.size * 10.0).rounded())), bold: style.bold, rgb: style.rgb)
        if cache[key] == nil {
            if cache.count > 256 { cache.removeAll() }
            guard let line = rasterizeLine(text, Double(style.size), style.bold, style.rgb) else { return }
            cache[key] = line
        }
        let line = cache[key]!
        let x0: Int
        switch style.align {
        case .left: x0 = x
        case .center: x0 = x - line.w / 2
        case .right: x0 = x - line.w
        }
        if style.shadow { blitShadow(&fb, fbW, fbH, line, x0 + 2, y + 2) }
        blitRGBA(&fb, fbW, fbH, line, x0, y)
    }
}

private func rasterizeLine(_ text: String, _ size: Double, _ bold: Bool, _ rgb: UInt32) -> CachedLine? {
    let fontName = (bold ? "AvenirNext-Bold" : "AvenirNext-DemiBold") as CFString
    let font = CTFontCreateWithName(fontName, CGFloat(size), nil)
    let attrs: [CFString: Any] = [kCTFontAttributeName: font, kCTForegroundColorFromContextAttributeName: kCFBooleanTrue!]
    guard let attrStr = CFAttributedStringCreate(nil, text as CFString, attrs as CFDictionary) else { return nil }
    let ctLine = CTLineCreateWithAttributedString(attrStr)
    var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
    let widthF = CTLineGetTypographicBounds(ctLine, &ascent, &descent, &leading)
    let w = max(Int(widthF.rounded(.up)) + 6, 1)
    let h = max(Int((ascent + descent).rounded(.up)) + 6, 1)
    var rgba = [UInt8](repeating: 0, count: w * h * 4)
    let cs = CGColorSpaceCreateDeviceRGB()
    rgba.withUnsafeMutableBytes { buf in
        guard let ctx = CGContext(data: buf.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                  space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return }
        ctx.setShouldAntialias(true)
        ctx.setShouldSmoothFonts(true)
        ctx.setFillColor(red: CGFloat((rgb >> 16) & 0xFF) / 255.0, green: CGFloat((rgb >> 8) & 0xFF) / 255.0,
                         blue: CGFloat(rgb & 0xFF) / 255.0, alpha: 1.0)
        ctx.textPosition = CGPoint(x: 2.0, y: descent + 3.0)
        CTLineDraw(ctLine, ctx)
    }
    return CachedLine(w: w, h: h, rgba: rgba)
}

private func clipRange(_ fbW: Int, _ fbH: Int, _ line: CachedLine, _ x0: Int, _ y0: Int) -> (Int, Int, Int, Int)? {
    let sxStart = max(-x0, 0)
    let syStart = max(-y0, 0)
    let sxEnd = max(min(fbW - x0, line.w), 0)
    let syEnd = max(min(fbH - y0, line.h), 0)
    if sxStart >= sxEnd || syStart >= syEnd { return nil }
    return (sxStart, syStart, sxEnd, syEnd)
}

private func blitShadow(_ fb: inout [UInt32], _ fbW: Int, _ fbH: Int, _ line: CachedLine, _ x0: Int, _ y0: Int) {
    guard let (sxS, syS, sxE, syE) = clipRange(fbW, fbH, line, x0, y0) else { return }
    for sy in syS ..< syE {
        let rowDst = (y0 + sy) * fbW
        let rowSrc = sy * line.w * 4
        for sx in sxS ..< sxE {
            let a = UInt32(line.rgba[rowSrc + sx * 4 + 3])
            if a == 0 { continue }
            let sa = (a * 190) / 255
            let inv = 255 - sa
            let di = rowDst + x0 + sx
            let dst = fb[di]
            let dr = (((dst >> 16) & 0xFF) * inv) / 255
            let dg = (((dst >> 8) & 0xFF) * inv) / 255
            let db = ((dst & 0xFF) * inv) / 255
            fb[di] = (dr << 16) | (dg << 8) | db
        }
    }
}

private func blitRGBA(_ fb: inout [UInt32], _ fbW: Int, _ fbH: Int, _ line: CachedLine, _ x0: Int, _ y0: Int) {
    guard let (sxS, syS, sxE, syE) = clipRange(fbW, fbH, line, x0, y0) else { return }
    for sy in syS ..< syE {
        let rowDst = (y0 + sy) * fbW
        let rowSrc = sy * line.w * 4
        for sx in sxS ..< sxE {
            let idx = rowSrc + sx * 4
            let a = UInt32(line.rgba[idx + 3])
            if a == 0 { continue }
            let di = rowDst + x0 + sx
            let sr = UInt32(line.rgba[idx]), sg = UInt32(line.rgba[idx + 1]), sb = UInt32(line.rgba[idx + 2])
            if a == 255 {
                fb[di] = (sr << 16) | (sg << 8) | sb
            } else {
                let inv = 255 - a
                let dst = fb[di]
                let dr = min(sr + (((dst >> 16) & 0xFF) * inv) / 255, 255)
                let dg = min(sg + (((dst >> 8) & 0xFF) * inv) / 255, 255)
                let db = min(sb + ((dst & 0xFF) * inv) / 255, 255)
                fb[di] = (dr << 16) | (dg << 8) | db
            }
        }
    }
}
