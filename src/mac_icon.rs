//! Sets the macOS Dock icon at runtime via `NSApplication.sharedApplication.setApplicationIconImage:`.
//!
//! Ensures the custom Repton icon appears in the macOS Dock even when running the
//! standalone binary directly from the terminal (`./target/release/bbc_repton` or `cargo run`).

#![cfg(target_os = "macos")]

use std::ffi::{c_void, CStr};

type Id = *mut c_void;

static ICON_PNG: &[u8] = include_bytes!("../assets/AppIcon.png");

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

fn sel(name: &CStr) -> Id {
    unsafe { sel_registerName(name.as_ptr()) }
}

pub fn set_dock_icon() {
    unsafe {
        let pool = objc_autoreleasePoolPush();

        let ns_data_cls = objc_getClass(c"NSData".as_ptr());
        let data_with_bytes: extern "C" fn(Id, Id, *const u8, usize) -> Id =
            std::mem::transmute(objc_msgSend as *const ());
        let ns_data = data_with_bytes(
            ns_data_cls,
            sel(c"dataWithBytes:length:"),
            ICON_PNG.as_ptr(),
            ICON_PNG.len(),
        );

        let ns_image_cls = objc_getClass(c"NSImage".as_ptr());
        let msg0: extern "C" fn(Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let msg1: extern "C" fn(Id, Id, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let msg1_void: extern "C" fn(Id, Id, Id) = std::mem::transmute(objc_msgSend as *const ());

        let alloc_img = msg0(ns_image_cls, sel(c"alloc"));
        let ns_img = msg1(alloc_img, sel(c"initWithData:"), ns_data);
        if !ns_img.is_null() {
            let ns_app_cls = objc_getClass(c"NSApplication".as_ptr());
            let app = msg0(ns_app_cls, sel(c"sharedApplication"));
            if !app.is_null() {
                msg1_void(app, sel(c"setApplicationIconImage:"), ns_img);
            }
            let release: extern "C" fn(Id, Id) = std::mem::transmute(objc_msgSend as *const ());
            release(ns_img, sel(c"release"));
        }

        objc_autoreleasePoolPop(pool);
    }
}
