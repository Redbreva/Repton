//! Sets the macOS Dock icon at runtime via `NSApplication.sharedApplication.setApplicationIconImage:`.
//!
//! When launched directly from the terminal (`./target/release/bbc_repton` or `cargo run`),
//! applies the embedded 256×256 `AppIcon_256.png` so the custom Repton icon appears in the Dock.
//! When launched from `BBC Repton.app`, macOS already loads the full multi-resolution `AppIcon.icns`.

#![cfg(target_os = "macos")]

use crate::mac_objc::{
    class, msg0, msg0_void, msg1, msg1_void, msg_bytes_len, sel, with_autorelease_pool,
};

static ICON_PNG: &[u8] = include_bytes!("../assets/AppIcon_256.png");
static ICON2_PNG: &[u8] = include_bytes!("../assets/AppIcon2_256.png");

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

pub fn set_dock_icon() {
    set_dock_icon_bytes(ICON_PNG);
}

pub fn set_dock_icon_repton2() {
    set_dock_icon_bytes(ICON2_PNG);
}

fn set_dock_icon_bytes(png_bytes: &[u8]) {
    // Inside a .app bundle, macOS natively displays the full multi-res AppIcon.icns.
    if let Ok(exe) = std::env::current_exe() {
        if exe.to_string_lossy().contains(".app/Contents/MacOS/") {
            return;
        }
    }

    with_autorelease_pool(|| unsafe {
        let ns_data = msg_bytes_len(
            class(c"NSData"),
            sel(c"dataWithBytes:length:"),
            png_bytes.as_ptr(),
            png_bytes.len(),
        );
        if ns_data.is_null() {
            return;
        }
        let alloc_img = msg0(class(c"NSImage"), sel(c"alloc"));
        let ns_img = msg1(alloc_img, sel(c"initWithData:"), ns_data);
        if !ns_img.is_null() {
            let app = msg0(class(c"NSApplication"), sel(c"sharedApplication"));
            msg1_void(app, sel(c"setApplicationIconImage:"), ns_img);
            msg0_void(ns_img, sel(c"release"));
        }
    });
}
