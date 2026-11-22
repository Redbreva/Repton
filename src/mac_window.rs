//! macOS native window helpers via Cocoa (`NSWindow`) FFI.
//!
//! Configures smooth aspect-ratio-locked resizing (`setContentAspectRatio:`),
//! minimum window size, black window background, and native macOS Full Screen
//! toggling (`toggleFullScreen:`) with clean post-exit frame synchronisation.

#![cfg(target_os = "macos")]

use std::ffi::c_void;

use crate::mac_objc::{
    class, msg0, msg1_rect_void, msg1_size_void, msg1_u64_void, msg1_void, msg_at, msg_rect,
    msg_u64, msg_usize, sel, with_autorelease_pool, NSSize,
};

const NS_WINDOW_STYLE_MASK_FULL_SCREEN: u64 = 1 << 14;
const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY: u64 = 1 << 7;

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

/// Lock the window's content aspect ratio during interactive resize dragging,
/// set a sensible minimum size, enable native macOS Full Screen, and set a black background.
pub fn configure_window(ns_window: *mut c_void, aspect_w: f64, aspect_h: f64) {
    if ns_window.is_null() {
        return;
    }
    with_autorelease_pool(|| unsafe {
        msg1_size_void(
            ns_window,
            sel(c"setContentAspectRatio:"),
            NSSize {
                width: aspect_w,
                height: aspect_h,
            },
        );
        msg1_size_void(
            ns_window,
            sel(c"setContentMinSize:"),
            NSSize {
                width: aspect_w * 0.5,
                height: aspect_h * 0.5,
            },
        );

        let cur_behavior = msg_u64(ns_window, sel(c"collectionBehavior"));
        msg1_u64_void(
            ns_window,
            sel(c"setCollectionBehavior:"),
            cur_behavior | NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY,
        );

        let black = msg0(class(c"NSColor"), sel(c"blackColor"));
        if !black.is_null() {
            msg1_void(ns_window, sel(c"setBackgroundColor:"), black);
        }
    });
}

/// Sync the `MTKView` subview frame and aspect-locked content size after exiting Full Screen
/// so macOS does not leave an empty band at the top of the window.
pub fn fix_after_fullscreen_exit(ns_window: *mut c_void, aspect_w: f64, aspect_h: f64) {
    if ns_window.is_null() {
        return;
    }
    with_autorelease_pool(|| unsafe {
        let content_view = msg0(ns_window, sel(c"contentView"));
        if content_view.is_null() {
            return;
        }
        let s_bounds = sel(c"bounds");
        let bounds = msg_rect(content_view, s_bounds);
        let target_w = bounds.size.width.max(aspect_w * 0.5);
        let target_h = (target_w * (aspect_h / aspect_w)).round();
        msg1_size_void(
            ns_window,
            sel(c"setContentSize:"),
            NSSize {
                width: target_w,
                height: target_h,
            },
        );
        msg1_size_void(
            ns_window,
            sel(c"setContentAspectRatio:"),
            NSSize {
                width: aspect_w,
                height: aspect_h,
            },
        );

        let new_bounds = msg_rect(content_view, s_bounds);
        let subviews = msg0(content_view, sel(c"subviews"));
        let count = msg_usize(subviews, sel(c"count"));
        let s_at = sel(c"objectAtIndex:");
        let s_set_frame = sel(c"setFrame:");
        for i in 0..count {
            let sub = msg_at(subviews, s_at, i);
            msg1_rect_void(sub, s_set_frame, new_bounds);
        }
    });
}

/// Toggle macOS native Full Screen mode on the given `NSWindow`.
pub fn toggle_fullscreen(ns_window: *mut c_void) {
    if ns_window.is_null() {
        return;
    }
    with_autorelease_pool(|| unsafe {
        msg1_void(ns_window, sel(c"toggleFullScreen:"), std::ptr::null_mut());
    });
}

/// Returns `true` if the `NSWindow` is currently in macOS Full Screen mode.
pub fn is_fullscreen(ns_window: *mut c_void) -> bool {
    if ns_window.is_null() {
        return false;
    }
    unsafe { (msg_u64(ns_window, sel(c"styleMask")) & NS_WINDOW_STYLE_MASK_FULL_SCREEN) != 0 }
}
