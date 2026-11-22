//! macOS native window helpers via Cocoa (`NSWindow`) FFI.
//!
//! Configures smooth aspect-ratio-locked resizing (`setContentAspectRatio:`),
//! minimum window size, and native macOS Full Screen toggling (`toggleFullScreen:`).

#![cfg(target_os = "macos")]

use std::ffi::{c_void, CStr};

type Id = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct NSPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NSSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NSRect {
    origin: NSPoint,
    size: NSSize,
}

const NS_WINDOW_STYLE_MASK_FULL_SCREEN: u64 = 1 << 14;
const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY: u64 = 1 << 7;

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const std::ffi::c_char) -> Id;
    fn sel_registerName(name: *const std::ffi::c_char) -> Id;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[inline]
fn sel(name: &CStr) -> Id {
    unsafe { sel_registerName(name.as_ptr()) }
}

/// Lock the window's content aspect ratio during interactive resize dragging,
/// set a sensible minimum size, and enable native macOS Full Screen support.
pub fn configure_window(ns_window: *mut c_void, aspect_w: f64, aspect_h: f64) {
    if ns_window.is_null() {
        return;
    }
    unsafe {
        let pool = objc_autoreleasePoolPush();

        let set_size: extern "C" fn(Id, Id, NSSize) =
            std::mem::transmute(objc_msgSend as *const ());
        set_size(
            ns_window,
            sel(c"setContentAspectRatio:"),
            NSSize {
                width: aspect_w,
                height: aspect_h,
            },
        );
        set_size(
            ns_window,
            sel(c"setContentMinSize:"),
            NSSize {
                width: aspect_w * 0.5,
                height: aspect_h * 0.5,
            },
        );

        let get_u64: extern "C" fn(Id, Id) -> u64 =
            std::mem::transmute(objc_msgSend as *const ());
        let set_u64: extern "C" fn(Id, Id, u64) =
            std::mem::transmute(objc_msgSend as *const ());
        let cur_behavior = get_u64(ns_window, sel(c"collectionBehavior"));
        set_u64(
            ns_window,
            sel(c"setCollectionBehavior:"),
            cur_behavior | NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY,
        );

        // Set window background to pure black so resize / fullscreen transitions never flash white
        let ns_color_cls = objc_getClass(c"NSColor".as_ptr());
        let msg0: extern "C" fn(Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let msg1_void: extern "C" fn(Id, Id, Id) = std::mem::transmute(objc_msgSend as *const ());
        let black = msg0(ns_color_cls, sel(c"blackColor"));
        if !black.is_null() {
            msg1_void(ns_window, sel(c"setBackgroundColor:"), black);
        }

        objc_autoreleasePoolPop(pool);
    }
}

/// Sync the `MTKView` subview frame and aspect-locked content size after exiting Full Screen
/// so macOS does not leave an empty band at the top of the window.
pub fn fix_after_fullscreen_exit(ns_window: *mut c_void, aspect_w: f64, aspect_h: f64) {
    if ns_window.is_null() {
        return;
    }
    unsafe {
        let pool = objc_autoreleasePoolPush();

        let msg0: extern "C" fn(Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let get_rect: extern "C" fn(Id, Id) -> NSRect =
            std::mem::transmute(objc_msgSend as *const ());
        let set_rect: extern "C" fn(Id, Id, NSRect) =
            std::mem::transmute(objc_msgSend as *const ());
        let set_size: extern "C" fn(Id, Id, NSSize) =
            std::mem::transmute(objc_msgSend as *const ());
        let get_count: extern "C" fn(Id, Id) -> usize =
            std::mem::transmute(objc_msgSend as *const ());
        let obj_at: extern "C" fn(Id, Id, usize) -> Id =
            std::mem::transmute(objc_msgSend as *const ());

        let content_view = msg0(ns_window, sel(c"contentView"));
        if !content_view.is_null() {
            let bounds = get_rect(content_view, sel(c"bounds"));
            let target_w = bounds.size.width.max(aspect_w * 0.5);
            let target_h = (target_w * (aspect_h / aspect_w)).round();
            set_size(
                ns_window,
                sel(c"setContentSize:"),
                NSSize {
                    width: target_w,
                    height: target_h,
                },
            );
            set_size(
                ns_window,
                sel(c"setContentAspectRatio:"),
                NSSize {
                    width: aspect_w,
                    height: aspect_h,
                },
            );

            // Force all child views (MTKView) to fill the restored contentView bounds exactly
            let new_bounds = get_rect(content_view, sel(c"bounds"));
            let subviews = msg0(content_view, sel(c"subviews"));
            if !subviews.is_null() {
                let count = get_count(subviews, sel(c"count"));
                for i in 0..count {
                    let sub = obj_at(subviews, sel(c"objectAtIndex:"), i);
                    if !sub.is_null() {
                        set_rect(sub, sel(c"setFrame:"), new_bounds);
                    }
                }
            }
        }

        objc_autoreleasePoolPop(pool);
    }
}

/// Toggle macOS native Full Screen mode on the given `NSWindow`.
pub fn toggle_fullscreen(ns_window: *mut c_void) {
    if ns_window.is_null() {
        return;
    }
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let msg1_void: extern "C" fn(Id, Id, Id) =
            std::mem::transmute(objc_msgSend as *const ());
        msg1_void(ns_window, sel(c"toggleFullScreen:"), std::ptr::null_mut());
        objc_autoreleasePoolPop(pool);
    }
}

/// Returns `true` if the `NSWindow` is currently in macOS Full Screen mode.
pub fn is_fullscreen(ns_window: *mut c_void) -> bool {
    if ns_window.is_null() {
        return false;
    }
    unsafe {
        let get_u64: extern "C" fn(Id, Id) -> u64 =
            std::mem::transmute(objc_msgSend as *const ());
        let mask = get_u64(ns_window, sel(c"styleMask"));
        (mask & NS_WINDOW_STYLE_MASK_FULL_SCREEN) != 0
    }
}
