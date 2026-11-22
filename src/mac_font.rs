//! Native macOS font renderer using Apple's built-in CoreText & CoreGraphics frameworks.
//!
//! Renders crisp anti-aliased macOS system typography (`AvenirNext-Bold` / `AvenirNext-DemiBold`)
//! directly into a `0x00RRGGBB` framebuffer, with an internal glyph-line cache so static text
//! incurs zero CoreText work per frame.

#![cfg(target_os = "macos")]

use std::collections::HashMap;
use std::ffi::{c_char, c_void, CString};

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFAllocatorRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFAttributedStringRef = *const c_void;
type CTFontRef = *const c_void;
type CTLineRef = *const c_void;
type CGContextRef = *mut c_void;
type CGColorSpaceRef = *const c_void;
type CGFloat = f64;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST: u32 = 1;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;

    fn CFStringCreateWithCString(
        alloc: CFAllocatorRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFDictionaryCreate(
        alloc: CFAllocatorRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        num_values: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFDictionaryRef;
    fn CFAttributedStringCreate(
        alloc: CFAllocatorRef,
        str_ref: CFStringRef,
        attributes: CFDictionaryRef,
    ) -> CFAttributedStringRef;
    fn CFRelease(cf: CFTypeRef);
}

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    static kCTFontAttributeName: CFStringRef;
    static kCTForegroundColorFromContextAttributeName: CFStringRef;

    fn CTFontCreateWithName(
        name: CFStringRef,
        size: CGFloat,
        matrix: *const c_void,
    ) -> CTFontRef;
    fn CTLineCreateWithAttributedString(attr_str: CFAttributedStringRef) -> CTLineRef;
    fn CTLineGetTypographicBounds(
        line: CTLineRef,
        ascent: *mut CGFloat,
        descent: *mut CGFloat,
        leading: *mut CGFloat,
    ) -> CGFloat;
    fn CTLineDraw(line: CTLineRef, ctx: CGContextRef);
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> CGColorSpaceRef;
    fn CGColorSpaceRelease(space: CGColorSpaceRef);
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: CGColorSpaceRef,
        bitmap_info: u32,
    ) -> CGContextRef;
    fn CGContextRelease(ctx: CGContextRef);
    fn CGContextSetRGBFillColor(
        ctx: CGContextRef,
        r: CGFloat,
        g: CGFloat,
        b: CGFloat,
        a: CGFloat,
    );
    fn CGContextSetTextPosition(ctx: CGContextRef, x: CGFloat, y: CGFloat);
    fn CGContextSetShouldAntialias(ctx: CGContextRef, should_antialias: bool);
    fn CGContextSetShouldSmoothFonts(ctx: CGContextRef, should_smooth: bool);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone)]
struct CachedLine {
    w: usize,
    h: usize,
    /// Premultiplied RGBA bytes (4 bytes per pixel)
    rgba: Vec<u8>,
}

pub struct MacFontRenderer {
    cache: HashMap<(String, u16, bool, u32), CachedLine>,
}

impl Default for MacFontRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl MacFontRenderer {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    pub fn draw_text(
        &mut self,
        fb: &mut [u32],
        fb_w: usize,
        fb_h: usize,
        text: &str,
        x: isize,
        y: isize,
        size: f32,
        bold: bool,
        rgb: u32,
        align: TextAlign,
        shadow: bool,
    ) {
        if text.is_empty() {
            return;
        }
        let key = (text.to_string(), (size * 10.0).round() as u16, bold, rgb);
        if !self.cache.contains_key(&key) {
            if self.cache.len() > 256 {
                self.cache.clear();
            }
            if let Some(line) = rasterize_line(text, size as f64, bold, rgb) {
                self.cache.insert(key.clone(), line);
            } else {
                return;
            }
        }
        let line = &self.cache[&key];
        let x0 = match align {
            TextAlign::Left => x,
            TextAlign::Center => x - (line.w as isize) / 2,
            TextAlign::Right => x - (line.w as isize),
        };
        if shadow {
            blit_shadow(fb, fb_w, fb_h, line, x0 + 2, y + 2);
        }
        blit_rgba(fb, fb_w, fb_h, line, x0, y);
    }
}

fn rasterize_line(text: &str, size: f64, bold: bool, rgb: u32) -> Option<CachedLine> {
    let c_text = CString::new(text).ok()?;
    let font_name = if bold {
        c"AvenirNext-Bold"
    } else {
        c"AvenirNext-DemiBold"
    };

    unsafe {
        let cf_font_name =
            CFStringCreateWithCString(std::ptr::null(), font_name.as_ptr(), K_CF_STRING_ENCODING_UTF8);
        let cf_text =
            CFStringCreateWithCString(std::ptr::null(), c_text.as_ptr(), K_CF_STRING_ENCODING_UTF8);
        if cf_font_name.is_null() || cf_text.is_null() {
            if !cf_font_name.is_null() {
                CFRelease(cf_font_name);
            }
            if !cf_text.is_null() {
                CFRelease(cf_text);
            }
            return None;
        }

        let ct_font = CTFontCreateWithName(cf_font_name, size, std::ptr::null());
        CFRelease(cf_font_name);
        if ct_font.is_null() {
            CFRelease(cf_text);
            return None;
        }

        let keys = [kCTFontAttributeName, kCTForegroundColorFromContextAttributeName];
        let vals = [ct_font, kCFBooleanTrue];
        let attrs = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            vals.as_ptr(),
            2,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        let attr_str = CFAttributedStringCreate(std::ptr::null(), cf_text, attrs);
        let ct_line = CTLineCreateWithAttributedString(attr_str);

        let mut ascent = 0.0_f64;
        let mut descent = 0.0_f64;
        let mut leading = 0.0_f64;
        let width_f = CTLineGetTypographicBounds(ct_line, &mut ascent, &mut descent, &mut leading);

        let w = (width_f.ceil() as usize + 6).max(1);
        let h = ((ascent + descent).ceil() as usize + 6).max(1);
        let mut rgba = vec![0u8; w * h * 4];

        let cs = CGColorSpaceCreateDeviceRGB();
        let ctx = CGBitmapContextCreate(
            rgba.as_mut_ptr() as *mut c_void,
            w,
            h,
            8,
            w * 4,
            cs,
            K_CG_IMAGE_ALPHA_PREMULTIPLIED_LAST,
        );
        if !ctx.is_null() {
            CGContextSetShouldAntialias(ctx, true);
            CGContextSetShouldSmoothFonts(ctx, true);
            let r = ((rgb >> 16) & 0xFF) as f64 / 255.0;
            let g = ((rgb >> 8) & 0xFF) as f64 / 255.0;
            let b = (rgb & 0xFF) as f64 / 255.0;
            CGContextSetRGBFillColor(ctx, r, g, b, 1.0);
            CGContextSetTextPosition(ctx, 2.0, descent + 3.0);
            CTLineDraw(ct_line, ctx);
            CGContextRelease(ctx);
        }

        CGColorSpaceRelease(cs);
        CFRelease(ct_line);
        CFRelease(attr_str);
        CFRelease(attrs);
        CFRelease(ct_font);
        CFRelease(cf_text);

        Some(CachedLine { w, h, rgba })
    }
}

fn blit_shadow(fb: &mut [u32], fb_w: usize, fb_h: usize, line: &CachedLine, x0: isize, y0: isize) {
    for sy in 0..line.h {
        let dy = y0 + sy as isize;
        if dy < 0 || dy >= fb_h as isize {
            continue;
        }
        let row_dst = (dy as usize) * fb_w;
        let row_src = sy * line.w * 4;
        for sx in 0..line.w {
            let dx = x0 + sx as isize;
            if dx < 0 || dx >= fb_w as isize {
                continue;
            }
            let a = line.rgba[row_src + sx * 4 + 3] as u32;
            if a == 0 {
                continue;
            }
            let sa = (a * 190) / 255;
            let inv = 255 - sa;
            let dst = fb[row_dst + dx as usize];
            let dr = (((dst >> 16) & 0xFF) * inv) / 255;
            let dg = (((dst >> 8) & 0xFF) * inv) / 255;
            let db = ((dst & 0xFF) * inv) / 255;
            fb[row_dst + dx as usize] = (dr << 16) | (dg << 8) | db;
        }
    }
}

fn blit_rgba(fb: &mut [u32], fb_w: usize, fb_h: usize, line: &CachedLine, x0: isize, y0: isize) {
    for sy in 0..line.h {
        let dy = y0 + sy as isize;
        if dy < 0 || dy >= fb_h as isize {
            continue;
        }
        let row_dst = (dy as usize) * fb_w;
        let row_src = sy * line.w * 4;
        for sx in 0..line.w {
            let dx = x0 + sx as isize;
            if dx < 0 || dx >= fb_w as isize {
                continue;
            }
            let idx = row_src + sx * 4;
            let a = line.rgba[idx + 3] as u32;
            if a == 0 {
                continue;
            }
            // Premultiplied alpha compositing
            let sr = line.rgba[idx] as u32;
            let sg = line.rgba[idx + 1] as u32;
            let sb = line.rgba[idx + 2] as u32;
            if a == 255 {
                fb[row_dst + dx as usize] = (sr << 16) | (sg << 8) | sb;
            } else {
                let inv = 255 - a;
                let dst = fb[row_dst + dx as usize];
                let dr = (sr + (((dst >> 16) & 0xFF) * inv) / 255).min(255);
                let dg = (sg + (((dst >> 8) & 0xFF) * inv) / 255).min(255);
                let db = (sb + ((dst & 0xFF) * inv) / 255).min(255);
                fb[row_dst + dx as usize] = (dr << 16) | (dg << 8) | db;
            }
        }
    }
}
