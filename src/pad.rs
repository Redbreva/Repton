//! Game controller support for Xbox and PS5 DualSense / PS4 DualShock controllers.
//!
//! Uses macOS `GCController` (`gc_pad`) first so Bluetooth DualSense and Xbox controllers
//! work seamlessly on Apple Silicon, falling back to `gilrs` for USB / other HID gamepads.
//!
//! Controls (when Controller mode is active via F9):
//! - D-Pad / Left Stick   : Move Repton (Up / Down / Left / Right)
//! - A / Cross (South)    : SPACE (Play / Resume / Close Map / Continue)
//! - B / Circle (East)    : RETURN (Status / Pause Screen) / Back on Levels
//! - Start / Options      : RETURN (in game) / SPACE (on menus)
//! - Y / Triangle (North) : M (Toggle Mini-Map on Screens A–H)
//! - LB+RB / L1+R1        : ESCAPE (Kill Repton if trapped — deliberate two-button chord)

use gilrs::{Axis, Button, GamepadId, Gilrs};

const DEADZONE: f32 = 0.40;
const AXIS_DOMINANCE: f32 = 1.25;
const STICK_SMOOTHING: f32 = 0.45;
const STICK_HOLD_FRAMES: u8 = 3; // ~60 ms at 50 Hz to avoid accidental twitch moves

#[derive(Clone, Copy, Default)]
pub struct PadInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub space_pressed: bool,
    pub return_pressed: bool,
    pub escape_pressed: bool,
    pub map_pressed: bool,
    pub password_pressed: bool,
    pub restart_pressed: bool,
    pub sound_on_pressed: bool,
    pub sound_off_pressed: bool,
    pub music_on_pressed: bool,
    pub music_off_pressed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadStyle {
    None,
    Xbox,
    PlayStation,
}

#[derive(Default)]
struct Reading {
    is_playstation: bool,
    stick_x: f32,
    stick_y: f32,
    dpad_up: bool,
    dpad_down: bool,
    dpad_left: bool,
    dpad_right: bool,
    south: bool,
    east: bool,
    north: bool,
    left_shoulder: bool,
    right_shoulder: bool,
    start: bool,
    select: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StickDir {
    None,
    Up,
    Down,
    Left,
    Right,
}

pub struct Pad {
    gilrs: Option<Gilrs>,
    id: Option<GamepadId>,
    pub connected: bool,
    pub use_controller: bool,
    pub style: PadStyle,
    prev_south: bool,
    prev_east: bool,
    prev_north: bool,
    prev_kill_chord: bool,
    prev_start: bool,
    prev_select: bool,
    smooth_x: f32,
    smooth_y: f32,
    pending_dir: StickDir,
    pending_frames: u8,
}

impl Default for Pad {
    fn default() -> Self {
        Self::new()
    }
}

impl Pad {
    pub fn new() -> Self {
        let mut p = Self {
            gilrs: Gilrs::new().ok(),
            id: None,
            connected: false,
            use_controller: false,
            style: PadStyle::None,
            prev_south: false,
            prev_east: false,
            prev_north: false,
            prev_kill_chord: false,
            prev_start: false,
            prev_select: false,
            smooth_x: 0.0,
            smooth_y: 0.0,
            pending_dir: StickDir::None,
            pending_frames: 0,
        };
        if let Some(r) = p.read() {
            p.connected = true;
            p.use_controller = true;
            p.style = if r.is_playstation {
                PadStyle::PlayStation
            } else {
                PadStyle::Xbox
            };
        }
        p
    }

    pub fn active_style(&self) -> PadStyle {
        if self.connected && self.use_controller {
            self.style
        } else {
            PadStyle::None
        }
    }

    pub fn toggle_mode(&mut self) {
        if self.connected {
            self.use_controller = !self.use_controller;
        } else {
            self.use_controller = false;
        }
    }

    fn read(&mut self) -> Option<Reading> {
        #[cfg(target_os = "macos")]
        if let Some(r) = crate::gc_pad::read() {
            return Some(Reading {
                is_playstation: r.is_playstation,
                stick_x: r.stick_x,
                stick_y: r.stick_y,
                dpad_up: r.dpad_up,
                dpad_down: r.dpad_down,
                dpad_left: r.dpad_left,
                dpad_right: r.dpad_right,
                south: r.south,
                east: r.east,
                north: r.north,
                left_shoulder: r.left_shoulder,
                right_shoulder: r.right_shoulder,
                start: r.start,
                select: r.select,
            });
        }

        let gilrs = self.gilrs.as_mut()?;
        while gilrs.next_event().is_some() {}
        let usable = |g: &Gilrs, id: GamepadId| g.connected_gamepad(id).is_some();
        if !self.id.is_some_and(|id| usable(gilrs, id)) {
            self.id = gilrs.gamepads().map(|(id, _)| id).next();
        }
        let pad = gilrs.connected_gamepad(self.id?)?;
        let name = pad.name().to_lowercase();
        let is_playstation = name.contains("dualshock")
            || name.contains("dualsense")
            || name.contains("playstation")
            || name.contains("sony")
            || name.contains("ps4")
            || name.contains("ps5");
        Some(Reading {
            is_playstation,
            stick_x: pad.value(Axis::LeftStickX),
            stick_y: pad.value(Axis::LeftStickY),
            dpad_up: pad.is_pressed(Button::DPadUp),
            dpad_down: pad.is_pressed(Button::DPadDown),
            dpad_left: pad.is_pressed(Button::DPadLeft),
            dpad_right: pad.is_pressed(Button::DPadRight),
            south: pad.is_pressed(Button::South),
            east: pad.is_pressed(Button::East),
            north: pad.is_pressed(Button::North),
            left_shoulder: pad.is_pressed(Button::LeftTrigger),
            right_shoulder: pad.is_pressed(Button::RightTrigger),
            start: pad.is_pressed(Button::Start),
            select: pad.is_pressed(Button::Select),
        })
    }

    /// Poll controller connection state and return `PadInput` if Controller mode is active.
    pub fn poll(&mut self, in_game: bool, on_password: bool) -> Option<PadInput> {
        let reading = self.read();
        let now_connected = reading.is_some();
        if now_connected != self.connected {
            self.connected = now_connected;
            // Automatically switch to controller when plugged in / paired,
            // and fall back to keyboard when disconnected.
            self.use_controller = now_connected;
        }

        let Some(r) = reading else {
            self.style = PadStyle::None;
            self.prev_south = false;
            self.prev_east = false;
            self.prev_north = false;
            self.prev_kill_chord = false;
            self.prev_start = false;
            self.prev_select = false;
            return None;
        };

        self.style = if r.is_playstation {
            PadStyle::PlayStation
        } else {
            PadStyle::Xbox
        };

        let kill_chord = r.left_shoulder && r.right_shoulder;
        let south_edge = r.south && !self.prev_south;
        let east_edge = r.east && !self.prev_east;
        let north_edge = r.north && !self.prev_north;
        let kill_chord_edge = kill_chord && !self.prev_kill_chord;
        let start_edge = r.start && !self.prev_start;
        let select_edge = r.select && !self.prev_select;

        self.prev_south = r.south;
        self.prev_east = r.east;
        self.prev_north = r.north;
        self.prev_kill_chord = kill_chord;
        self.prev_start = r.start;
        self.prev_select = r.select;

        if !self.use_controller {
            return None;
        }

        // 4-way movement: D-Pad (instant) + Left Stick (wider null zone, smoothed, debounced)
        let mut up = r.dpad_up;
        let mut down = r.dpad_down;
        let mut left = r.dpad_left;
        let mut right = r.dpad_right;

        // Low-pass smooth the analog stick so quick thumb jitter is damped
        self.smooth_x += (r.stick_x - self.smooth_x) * STICK_SMOOTHING;
        self.smooth_y += (r.stick_y - self.smooth_y) * STICK_SMOOTHING;

        if !up && !down && !left && !right {
            let ax = self.smooth_x.abs();
            let ay = self.smooth_y.abs();
            let desired = if ay >= DEADZONE && ay >= ax * AXIS_DOMINANCE {
                if self.smooth_y > 0.0 {
                    StickDir::Up
                } else {
                    StickDir::Down
                }
            } else if ax >= DEADZONE && ax >= ay * AXIS_DOMINANCE {
                if self.smooth_x < 0.0 {
                    StickDir::Left
                } else {
                    StickDir::Right
                }
            } else {
                StickDir::None
            };

            if desired == StickDir::None {
                self.pending_dir = StickDir::None;
                self.pending_frames = 0;
            } else if desired == self.pending_dir {
                self.pending_frames = self.pending_frames.saturating_add(1);
            } else {
                self.pending_dir = desired;
                self.pending_frames = 1;
            }

            if self.pending_frames >= STICK_HOLD_FRAMES {
                match self.pending_dir {
                    StickDir::Up => up = true,
                    StickDir::Down => down = true,
                    StickDir::Left => left = true,
                    StickDir::Right => right = true,
                    StickDir::None => {}
                }
            }
        } else {
            self.pending_dir = StickDir::None;
            self.pending_frames = 0;
        }

        Some(PadInput {
            up,
            down,
            left,
            right,
            space_pressed: south_edge || (!in_game && !on_password && start_edge),
            return_pressed: (!on_password && east_edge) || (in_game && start_edge),
            escape_pressed: kill_chord_edge || select_edge || (on_password && east_edge),
            map_pressed: north_edge,
            ..PadInput::default()
        })
    }
}
