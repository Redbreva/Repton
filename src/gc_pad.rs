//! macOS native GameController.framework (`GCController`) reader via the Objective-C runtime.
//!
//! macOS handles Bluetooth PS5 DualSense, PS4 DualShock, and Xbox controllers natively
//! through `GCController` (whereas raw HID libraries like `gilrs` miss Bluetooth DualSense
//! events on macOS). No extra crate needed — links directly against Apple's built-in
//! `GameController` and `Foundation` frameworks.

#![cfg(target_os = "macos")]

use std::ffi::{c_void, CStr};

type Id = *mut c_void;

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const std::ffi::c_char) -> Id;
    fn sel_registerName(name: *const std::ffi::c_char) -> Id;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[link(name = "GameController", kind = "framework")]
extern "C" {}

#[link(name = "Foundation", kind = "framework")]
extern "C" {}

fn sel(name: &CStr) -> Id {
    unsafe { sel_registerName(name.as_ptr()) }
}

fn obj(o: Id, name: &CStr) -> Id {
    if o.is_null() {
        return o;
    }
    let f: extern "C" fn(Id, Id) -> Id = unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    f(o, sel(name))
}

fn float(o: Id, name: &CStr) -> f32 {
    if o.is_null() {
        return 0.0;
    }
    let f: extern "C" fn(Id, Id) -> f32 = unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    f(o, sel(name))
}

fn boolean(o: Id, name: &CStr) -> bool {
    if o.is_null() {
        return false;
    }
    let f: extern "C" fn(Id, Id) -> i8 = unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    f(o, sel(name)) != 0
}

fn count(o: Id) -> usize {
    if o.is_null() {
        return 0;
    }
    let f: extern "C" fn(Id, Id) -> usize = unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    f(o, sel(c"count"))
}

fn at(o: Id, i: usize) -> Id {
    let f: extern "C" fn(Id, Id, usize) -> Id =
        unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    f(o, sel(c"objectAtIndex:"), i)
}

fn pressed(pad: Id, button: &CStr) -> bool {
    boolean(obj(pad, button), c"isPressed")
}

/// Instantaneous state of the first connected extended gamepad (PS5 DualSense / PS4 DualShock / Xbox).
pub struct GcReading {
    pub stick_x: f32,
    pub stick_y: f32,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub south: bool,  // A (Xbox) / Cross (PS)
    pub east: bool,   // B (Xbox) / Circle (PS)
    pub north: bool,  // Y (Xbox) / Triangle (PS)
    pub start: bool,  // Menu (Xbox) / Options (PS)
    pub select: bool, // View (Xbox) / Share-Create (PS)
}

pub fn read() -> Option<GcReading> {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let r = read_inner();
        objc_autoreleasePoolPop(pool);
        r
    }
}

unsafe fn read_inner() -> Option<GcReading> {
    let class = objc_getClass(c"GCController".as_ptr());
    let list = obj(class, c"controllers");
    for i in 0..count(list) {
        let pad = obj(at(list, i), c"extendedGamepad");
        if pad.is_null() {
            continue;
        }
        let stick = obj(pad, c"leftThumbstick");
        let dpad = obj(pad, c"dpad");
        return Some(GcReading {
            stick_x: float(obj(stick, c"xAxis"), c"value"),
            stick_y: float(obj(stick, c"yAxis"), c"value"),
            dpad_up: pressed(dpad, c"up"),
            dpad_down: pressed(dpad, c"down"),
            dpad_left: pressed(dpad, c"left"),
            dpad_right: pressed(dpad, c"right"),
            south: pressed(pad, c"buttonA"),
            east: pressed(pad, c"buttonB"),
            north: pressed(pad, c"buttonY"),
            start: pressed(pad, c"buttonMenu"),
            select: pressed(pad, c"buttonOptions"),
        });
    }
    None
}
