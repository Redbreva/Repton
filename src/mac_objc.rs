#![allow(clippy::missing_safety_doc)]
//! Shared Objective-C runtime FFI helpers for macOS (`AppKit` / `GameController`).
//!
//! Isolates raw `objc_msgSend` casts and autorelease pool management in one module
//! so `mac_icon`, `mac_window`, and `gc_pad` stay concise and free of duplicated FFI.

#![cfg(target_os = "macos")]

use std::ffi::{c_char, c_void, CStr};

pub type Id = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NSPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NSSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NSRect {
    pub origin: NSPoint,
    pub size: NSSize,
}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[inline]
pub fn class(name: &CStr) -> Id {
    unsafe { objc_getClass(name.as_ptr()) }
}

#[inline]
pub fn sel(name: &CStr) -> Id {
    unsafe { sel_registerName(name.as_ptr()) }
}

/// Run `f` inside a fresh Objective-C autorelease pool.
#[inline]
pub fn with_autorelease_pool<R>(f: impl FnOnce() -> R) -> R {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let res = f();
        objc_autoreleasePoolPop(pool);
        res
    }
}

#[inline]
pub unsafe fn msg0(obj: Id, s: Id) -> Id {
    if obj.is_null() {
        return std::ptr::null_mut();
    }
    let f: extern "C" fn(Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s)
}

#[inline]
pub unsafe fn msg0_void(obj: Id, s: Id) {
    if obj.is_null() {
        return;
    }
    let f: extern "C" fn(Id, Id) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s);
}

#[inline]
pub unsafe fn msg1(obj: Id, s: Id, arg: Id) -> Id {
    if obj.is_null() {
        return std::ptr::null_mut();
    }
    let f: extern "C" fn(Id, Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s, arg)
}

#[inline]
pub unsafe fn msg1_void(obj: Id, s: Id, arg: Id) {
    if obj.is_null() {
        return;
    }
    let f: extern "C" fn(Id, Id, Id) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s, arg);
}

#[inline]
pub unsafe fn msg_f32(obj: Id, s: Id) -> f32 {
    if obj.is_null() {
        return 0.0;
    }
    let f: extern "C" fn(Id, Id) -> f32 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s)
}

#[inline]
pub unsafe fn msg_bool(obj: Id, s: Id) -> bool {
    if obj.is_null() {
        return false;
    }
    let f: extern "C" fn(Id, Id) -> i8 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s) != 0
}

#[inline]
pub unsafe fn msg_usize(obj: Id, s: Id) -> usize {
    if obj.is_null() {
        return 0;
    }
    let f: extern "C" fn(Id, Id) -> usize = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s)
}

#[inline]
pub unsafe fn msg_u64(obj: Id, s: Id) -> u64 {
    if obj.is_null() {
        return 0;
    }
    let f: extern "C" fn(Id, Id) -> u64 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s)
}

#[inline]
pub unsafe fn msg1_u64_void(obj: Id, s: Id, arg: u64) {
    if obj.is_null() {
        return;
    }
    let f: extern "C" fn(Id, Id, u64) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s, arg);
}

#[inline]
pub unsafe fn msg_at(obj: Id, s: Id, idx: usize) -> Id {
    if obj.is_null() {
        return std::ptr::null_mut();
    }
    let f: extern "C" fn(Id, Id, usize) -> Id = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s, idx)
}

#[inline]
pub unsafe fn msg_rect(obj: Id, s: Id) -> NSRect {
    let f: extern "C" fn(Id, Id) -> NSRect = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s)
}

#[inline]
pub unsafe fn msg_point(obj: Id, s: Id) -> NSPoint {
    let f: extern "C" fn(Id, Id) -> NSPoint = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s)
}

#[inline]
pub unsafe fn msg_convert_point(obj: Id, s: Id, pt: NSPoint, from_view: Id) -> NSPoint {
    let f: extern "C" fn(Id, Id, NSPoint, Id) -> NSPoint =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, s, pt, from_view)
}

#[inline]
pub unsafe fn msg1_rect_void(obj: Id, s: Id, rect: NSRect) {
    if obj.is_null() {
        return;
    }
    let f: extern "C" fn(Id, Id, NSRect) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s, rect);
}

#[inline]
pub unsafe fn msg1_size_void(obj: Id, s: Id, size: NSSize) {
    if obj.is_null() {
        return;
    }
    let f: extern "C" fn(Id, Id, NSSize) = std::mem::transmute(objc_msgSend as *const ());
    f(obj, s, size);
}

#[inline]
pub unsafe fn msg_bytes_len(obj: Id, s: Id, ptr: *const u8, len: usize) -> Id {
    if obj.is_null() {
        return std::ptr::null_mut();
    }
    let f: extern "C" fn(Id, Id, *const u8, usize) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, s, ptr, len)
}

/// Convert an `NSString*` into a Rust `String` via `[ns_str UTF8String]`.
pub unsafe fn nsstring_to_string(ns_str: Id) -> Option<String> {
    if ns_str.is_null() {
        return None;
    }
    let f: extern "C" fn(Id, Id) -> *const c_char = std::mem::transmute(objc_msgSend as *const ());
    let ptr = f(ns_str, sel(c"UTF8String"));
    if ptr.is_null() {
        return None;
    }
    Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
}

/// Create an autoreleased `NSString*` from a NUL-terminated UTF-8 `CStr`.
pub unsafe fn nsstring_from_cstr(s: &CStr) -> Id {
    let f: extern "C" fn(Id, Id, *const c_char) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    f(class(c"NSString"), sel(c"stringWithUTF8String:"), s.as_ptr())
}
