#![allow(clippy::not_unsafe_ptr_arg_deref)]
//! macOS native window helpers via Cocoa (`NSWindow`) FFI.
//!
//! Configures smooth aspect-ratio-locked resizing (`setContentAspectRatio:`),
//! minimum window size, black window background, and native macOS Full Screen
//! toggling (`toggleFullScreen:`) with clean post-exit frame synchronisation.

#![cfg(target_os = "macos")]

use std::ffi::c_void;

use crate::mac_objc::{
    class, msg0, msg1, msg1_rect_void, msg1_size_void, msg1_u64_void, msg1_void, msg_at, msg_bool,
    msg_convert_point, msg_point, msg_rect, msg_u64, msg_usize, nsstring_from_cstr,
    nsstring_to_string, sel, with_autorelease_pool, NSSize,
};

const NS_WINDOW_STYLE_MASK_FULL_SCREEN: u64 = 1 << 14;
const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY: u64 = 1 << 7;
const K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE: i32 = 0;
pub const K_VK_ANSI_F: u16 = 0x03;
pub const K_VK_ANSI_V: u16 = 0x09;
const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 0x0010_0000;
const K_CG_EVENT_FLAG_MASK_CONTROL: u64 = 0x0004_0000;

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
    fn CGEventSourceFlagsState(state_id: i32) -> u64;
}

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

/// Returns `true` if `Cmd+<vk>` (without `Ctrl`) is physically held while this window is active.
/// Queries CoreGraphics hardware key state directly so macOS's missing `keyUp` on `Cmd+key`
/// never gets keys stuck in `minifb`.
pub fn is_cmd_key_held(ns_window: *mut c_void, vk: u16) -> bool {
    if ns_window.is_null() {
        return false;
    }
    unsafe {
        if !msg_bool(ns_window, sel(c"isKeyWindow")) {
            return false;
        }
        let flags = CGEventSourceFlagsState(K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE);
        let cmd = (flags & K_CG_EVENT_FLAG_MASK_COMMAND) != 0;
        let ctrl = (flags & K_CG_EVENT_FLAG_MASK_CONTROL) != 0;
        cmd && !ctrl && CGEventSourceKeyState(K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE, vk)
    }
}

/// Returns `true` if the Command modifier is currently physically held.
pub fn is_cmd_held() -> bool {
    unsafe {
        (CGEventSourceFlagsState(K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE)
            & K_CG_EVENT_FLAG_MASK_COMMAND)
            != 0
    }
}

/// Returns `true` if the given macOS virtual keycode is currently physically held.
pub fn is_vk_held(vk: u16) -> bool {
    unsafe { CGEventSourceKeyState(K_CG_EVENT_SOURCE_STATE_COMBINED_SESSION_STATE, vk) }
}

/// Read plain UTF-8 text from the macOS system clipboard (`NSPasteboard`).
pub fn read_clipboard_string() -> Option<String> {
    with_autorelease_pool(|| unsafe {
        let pb = msg0(class(c"NSPasteboard"), sel(c"generalPasteboard"));
        if pb.is_null() {
            return None;
        }
        let ptype = nsstring_from_cstr(c"public.utf8-plain-text");
        let ns_str = msg1(pb, sel(c"stringForType:"), ptype);
        nsstring_to_string(ns_str)
    })
}

/// Returns `(mouse_x, mouse_y, content_w, content_h)` in top-left-origin logical points
/// directly from Cocoa's `contentView`, avoiding `minifb`'s Retina `drawableSize` / titlebar
/// mismatch in resized and Full Screen windows. Returns `None` if the cursor is outside.
pub fn mouse_in_content(ns_window: *mut c_void) -> Option<(f32, f32, f32, f32)> {
    if ns_window.is_null() {
        return None;
    }
    with_autorelease_pool(|| unsafe {
        let content_view = msg0(ns_window, sel(c"contentView"));
        if content_view.is_null() {
            return None;
        }
        let bounds = msg_rect(content_view, sel(c"bounds"));
        let cw = bounds.size.width as f32;
        let ch = bounds.size.height as f32;
        if cw <= 0.0 || ch <= 0.0 {
            return None;
        }
        let win_pt = msg_point(ns_window, sel(c"mouseLocationOutsideOfEventStream"));
        let view_pt = msg_convert_point(
            content_view,
            sel(c"convertPoint:fromView:"),
            win_pt,
            std::ptr::null_mut(),
        );
        let mx = view_pt.x as f32;
        let my = ch - view_pt.y as f32;
        if mx >= 0.0 && mx < cw && my >= 0.0 && my < ch {
            Some((mx, my, cw, ch))
        } else {
            None
        }
    })
}
