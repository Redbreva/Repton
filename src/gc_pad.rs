//! macOS native GameController.framework (`GCController`) reader via the Objective-C runtime.
//!
//! Caches the `GCController` class and all Objective-C selectors once in a `OnceLock`
//! so polling at 50 Hz incurs zero runtime selector lookups.

#![cfg(target_os = "macos")]

use std::sync::OnceLock;

use crate::mac_objc::{
    class, msg0, msg_at, msg_bool, msg_f32, msg_usize, nsstring_to_string, sel,
    with_autorelease_pool, Id,
};

#[link(name = "GameController", kind = "framework")]
extern "C" {}

#[link(name = "Foundation", kind = "framework")]
extern "C" {}

struct GcSelectors {
    cls_controller: usize,
    controllers: usize,
    count: usize,
    object_at: usize,
    extended_gamepad: usize,
    vendor_name: usize,
    product_category: usize,
    left_thumbstick: usize,
    x_axis: usize,
    y_axis: usize,
    value: usize,
    dpad: usize,
    up: usize,
    down: usize,
    left: usize,
    right: usize,
    button_a: usize,
    button_b: usize,
    button_y: usize,
    left_shoulder: usize,
    right_shoulder: usize,
    button_menu: usize,
    button_options: usize,
    is_pressed: usize,
}

static GC_SEL: OnceLock<GcSelectors> = OnceLock::new();

fn selectors() -> &'static GcSelectors {
    GC_SEL.get_or_init(|| GcSelectors {
        cls_controller: class(c"GCController") as usize,
        controllers: sel(c"controllers") as usize,
        count: sel(c"count") as usize,
        object_at: sel(c"objectAtIndex:") as usize,
        extended_gamepad: sel(c"extendedGamepad") as usize,
        vendor_name: sel(c"vendorName") as usize,
        product_category: sel(c"productCategory") as usize,
        left_thumbstick: sel(c"leftThumbstick") as usize,
        x_axis: sel(c"xAxis") as usize,
        y_axis: sel(c"yAxis") as usize,
        value: sel(c"value") as usize,
        dpad: sel(c"dpad") as usize,
        up: sel(c"up") as usize,
        down: sel(c"down") as usize,
        left: sel(c"left") as usize,
        right: sel(c"right") as usize,
        button_a: sel(c"buttonA") as usize,
        button_b: sel(c"buttonB") as usize,
        button_y: sel(c"buttonY") as usize,
        left_shoulder: sel(c"leftShoulder") as usize,
        right_shoulder: sel(c"rightShoulder") as usize,
        button_menu: sel(c"buttonMenu") as usize,
        button_options: sel(c"buttonOptions") as usize,
        is_pressed: sel(c"isPressed") as usize,
    })
}

/// Instantaneous state of the first connected extended gamepad (PS5 DualSense / PS4 DualShock / Xbox).
pub struct GcReading {
    pub is_playstation: bool,
    pub stick_x: f32,
    pub stick_y: f32,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub south: bool,          // A (Xbox) / Cross (PS)
    pub east: bool,           // B (Xbox) / Circle (PS)
    pub north: bool,          // Y (Xbox) / Triangle (PS)
    pub left_shoulder: bool,  // LB (Xbox) / L1 (PS)
    pub right_shoulder: bool, // RB (Xbox) / R1 (PS)
    pub start: bool,          // Menu (Xbox) / Options (PS)
    pub select: bool,         // View (Xbox) / Share-Create (PS)
}

pub fn read() -> Option<GcReading> {
    with_autorelease_pool(|| unsafe { read_inner() })
}

unsafe fn read_inner() -> Option<GcReading> {
    let s = selectors();
    let list = msg0(s.cls_controller as Id, s.controllers as Id);
    let n = msg_usize(list, s.count as Id);
    for i in 0..n {
        let ctrl = msg_at(list, s.object_at as Id, i);
        let pad = msg0(ctrl, s.extended_gamepad as Id);
        if pad.is_null() {
            continue;
        }
        let stick = msg0(pad, s.left_thumbstick as Id);
        let dpad = msg0(pad, s.dpad as Id);
        let vendor = nsstring_to_string(msg0(ctrl, s.vendor_name as Id)).unwrap_or_default();
        let category = nsstring_to_string(msg0(ctrl, s.product_category as Id)).unwrap_or_default();
        let combined = format!("{} {}", vendor, category).to_lowercase();
        let is_playstation = combined.contains("dualshock")
            || combined.contains("dualsense")
            || combined.contains("playstation")
            || combined.contains("sony")
            || combined.contains("ps4")
            || combined.contains("ps5");
        let is_pressed = |target: Id, btn_sel: usize| -> bool {
            msg_bool(msg0(target, btn_sel as Id), s.is_pressed as Id)
        };
        return Some(GcReading {
            is_playstation,
            stick_x: msg_f32(msg0(stick, s.x_axis as Id), s.value as Id),
            stick_y: msg_f32(msg0(stick, s.y_axis as Id), s.value as Id),
            dpad_up: is_pressed(dpad, s.up),
            dpad_down: is_pressed(dpad, s.down),
            dpad_left: is_pressed(dpad, s.left),
            dpad_right: is_pressed(dpad, s.right),
            south: is_pressed(pad, s.button_a),
            east: is_pressed(pad, s.button_b),
            north: is_pressed(pad, s.button_y),
            left_shoulder: is_pressed(pad, s.left_shoulder),
            right_shoulder: is_pressed(pad, s.right_shoulder),
            start: is_pressed(pad, s.button_menu),
            select: is_pressed(pad, s.button_options),
        });
    }
    None
}
